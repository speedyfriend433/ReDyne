//! Summarize binary hardening metadata for the security posture dashboard.
use crate::abi::*;
use crate::ffi::{copy_text, into_array, take_array, view};
use crate::symbols::{symbol_table_find_by_name_sorted, symbol_table_sort_by_name};
use std::ffi::{c_char, CStr};

use crate::abi::{
    SECURITY_SEVERITY_CRITICAL as CRITICAL, SECURITY_SEVERITY_HIGH as HIGH,
    SECURITY_SEVERITY_INFO as INFO, SECURITY_SEVERITY_LOW as LOW,
    SECURITY_SEVERITY_MEDIUM as MEDIUM,
};
use crate::abi::{
    SECURITY_STATUS_ABSENT as ABSENT, SECURITY_STATUS_NOT_APPLICABLE as NA,
    SECURITY_STATUS_PRESENT as PRESENT, SECURITY_STATUS_UNCERTAIN as UNCERTAIN,
};

type Assessment = (SecurityStatus, SecuritySeverity, &'static str);
const NO_CONTEXT: Assessment = (UNCERTAIN, INFO, "No binary context available");
const NO_SYMBOLS: Assessment = (UNCERTAIN, INFO, "No symbol table available for analysis");

fn finding(
    name: &str,
    description: &str,
    (status, severity, detail): Assessment,
) -> SecurityFinding {
    let mut result = SecurityFinding {
        status,
        severity,
        ..Default::default()
    };
    copy_text(&mut result.name, name.as_bytes());
    copy_text(&mut result.description, description.as_bytes());
    copy_text(&mut result.detail, detail.as_bytes());
    result
}

const DANGEROUS: &[(&CStr, &str, SecuritySeverity)] = &[
    (
        c"_system",
        "Executes shell commands, potential injection",
        HIGH,
    ),
    (c"_popen", "Opens pipe to shell, potential injection", HIGH),
    (c"_dlopen", "Dynamic library loading", MEDIUM),
    (c"_exec", "Process execution", HIGH),
    (c"_execv", "Process execution", HIGH),
    (c"_execve", "Process execution", HIGH),
    (c"_execvp", "Process execution", HIGH),
    (c"_fork", "Process forking", MEDIUM),
    (c"_ptrace", "Process tracing / anti-debug", MEDIUM),
    (c"_task_for_pid", "Task port access", HIGH),
];
const INSECURE: &[(&CStr, &str, SecuritySeverity)] = &[
    (c"_gets", "Buffer overflow, use fgets instead", CRITICAL),
    (c"_strcpy", "Use strlcpy instead", MEDIUM),
    (c"_strcat", "Use strlcat instead", MEDIUM),
    (c"_sprintf", "Use snprintf instead", MEDIUM),
    (c"_scanf", "Potential buffer overflow", LOW),
    (c"_alloca", "Stack overflow risk", LOW),
];
const ENTITLEMENTS: &[(&[u8], &str)] = &[
    (
        b"get-task-allow",
        "Debug entitlement, should not be in production",
    ),
    (b"task_for_pid-allow", "Allows inspecting other processes"),
    (b"com.apple.private", "Uses private Apple entitlements"),
    (
        b"com.apple.security.cs.disable-library-validation",
        "Disables library validation",
    ),
    (
        b"com.apple.security.cs.allow-unsigned-executable-memory",
        "Allows unsigned executable memory",
    ),
];

unsafe fn imported_apis(
    ctx: *mut SymbolTableContext,
    checks: &[(&CStr, &str, SecuritySeverity)],
) -> Vec<DangerousAPIEntry> {
    let Some(ctx) = ctx.as_ref() else {
        return Vec::new();
    };
    let symbols = view(ctx.symbols, ctx.symbol_count as usize);
    checks
        .iter()
        .filter_map(|&(name, risk, severity)| {
            let pos = symbol_table_find_by_name_sorted(ctx as *const _ as *mut _, name.as_ptr());
            if pos < 0 || symbols.get(pos as usize)?.r#type != SYMBOL_TYPE_UNDEFINED {
                return None;
            }
            let mut entry = DangerousAPIEntry {
                severity,
                is_imported: true,
                ..Default::default()
            };
            copy_text(&mut entry.function_name, name.to_bytes());
            copy_text(&mut entry.risk_description, risk.as_bytes());
            Some(entry)
        })
        .collect()
}

unsafe fn check_entitlements(result: &mut SecurityAnalysisResult, info: Option<&EntitlementsInfo>) {
    let Some(info) = info else {
        return;
    };
    let xml = view(info.entitlements_xml.cast::<u8>(), info.xml_length);
    for &(key, description) in ENTITLEMENTS {
        if xml.windows(key.len()).any(|window| window == key) {
            copy_text(
                &mut result.dangerous_entitlements[result.dangerous_entitlement_count as usize],
                description.as_bytes(),
            );
            result.dangerous_entitlement_count += 1;
        }
    }
    result.has_dangerous_entitlements = result.dangerous_entitlement_count != 0;
}

unsafe fn protections(
    result: &mut SecurityAnalysisResult,
    ctx: Option<&MachOContext>,
    symbols: *mut SymbolTableContext,
    signature: Option<&CodeSignatureInfo>,
) {
    let has = |name: &CStr| symbol_table_find_by_name_sorted(symbols, name.as_ptr()) >= 0;
    result.pie = finding(
        "PIE (Position Independent Executable)",
        "ASLR support through position-independent code",
        ctx.map_or(NO_CONTEXT, |c| {
            if c.header.filetype == 6 {
                (
                    NA,
                    INFO,
                    "Dynamic libraries are always position-independent",
                )
            } else if c.header.flags & 0x20_0000 != 0 {
                (
                    PRESENT,
                    INFO,
                    "Binary is position-independent, ASLR enabled",
                )
            } else {
                (
                    ABSENT,
                    HIGH,
                    "Binary is not position-independent, ASLR may not be effective",
                )
            }
        }),
    );
    result.arc = finding("ARC (Automatic Reference Counting)", "Memory management safety through ARC",
        symbols.as_ref().map_or(NO_SYMBOLS,|s| {
            if [c"_objc_release",c"_objc_retain",c"_objc_storeStrong",c"_objc_autoreleaseReturnValue"].into_iter().any(has) {
                (PRESENT,INFO,"Likely uses ARC (ARC runtime symbols detected)")
            } else if view(s.symbols,s.symbol_count as usize).iter().any(|symbol| !symbol.name.is_null() &&
                CStr::from_ptr(symbol.name).to_bytes().windows(6).any(|s| s == b"_OBJC_" || s == b"_objc_")) {
                (ABSENT,MEDIUM,"Objective-C symbols present but no ARC runtime symbols found; may use manual retain/release")
            } else { (NA,INFO,"No Objective-C symbols detected; ARC is not applicable") }
        }));
    result.stack_canaries = finding(
        "Stack Canaries",
        "Stack buffer overflow protection",
        if symbols.is_null() {
            NO_SYMBOLS
        } else if has(c"___stack_chk_fail") || has(c"___stack_chk_guard") {
            (
                PRESENT,
                INFO,
                "Stack canary symbols detected (-fstack-protector enabled)",
            )
        } else {
            (
                ABSENT,
                HIGH,
                "No stack canary symbols found; binary may be vulnerable to stack buffer overflows",
            )
        },
    );
    result.nx_heap = finding("NX Heap","Non-executable heap memory",ctx.map_or(NO_CONTEXT,|c| {
        if c.header.flags & 0x100_0000 != 0 { (PRESENT,INFO,"MH_NO_HEAP_EXECUTION flag is set; heap is non-executable") }
        else { (UNCERTAIN,LOW,"MH_NO_HEAP_EXECUTION flag not set; most modern systems enforce this regardless") }
    }));
    result.nx_stack = finding("NX Stack","Non-executable stack memory",ctx.map_or(NO_CONTEXT,|c| {
        if c.header.flags & 0x2_0000 != 0 { (ABSENT,CRITICAL,"MH_ALLOW_STACK_EXECUTION is set; stack is executable, enabling stack-based code execution attacks") }
        else { (PRESENT,INFO,"Stack is non-executable (W^X enforced)") }
    }));
    result.code_signing = finding(
        "Code Signing",
        "Binary code signature information",
        match signature {
            None => (UNCERTAIN, INFO, "No code signature information available"),
            Some(s) if !s.is_signed => (ABSENT, HIGH, "Binary is not code signed"),
            Some(s) if s.is_adhoc_signed => (
                PRESENT,
                MEDIUM,
                "Binary is ad-hoc signed (no identity verification)",
            ),
            Some(_) => (PRESENT, INFO, "Binary contains an embedded code signature"),
        },
    );
    result.encryption = finding(
        "Encryption",
        "Binary encryption (App Store FairPlay DRM)",
        ctx.map_or(NO_CONTEXT, |c| {
            if !c.is_encrypted {
                (
                    ABSENT,
                    INFO,
                    "Binary is not encrypted (normal for development builds or decrypted binaries)",
                )
            } else if c.cryptid == 0 {
                (
                    ABSENT,
                    LOW,
                    "Encryption header present but cryptid is 0 (binary has been decrypted)",
                )
            } else {
                (PRESENT, INFO, "Binary is encrypted (FairPlay DRM active)")
            }
        }),
    );
    result.restrict_segment = finding("__RESTRICT Segment","Prevention of DYLD_INSERT_LIBRARIES injection",ctx.map_or(NO_CONTEXT,|c| {
        let present = view(c.segments,c.segment_count as usize).iter().any(|s| {
            s.segname.iter().copied().take_while(|b| *b != 0).map(|b| b as u8).eq(b"__RESTRICT".iter().copied())
        });
        if present { (PRESENT,INFO,"__RESTRICT segment present; DYLD_INSERT_LIBRARIES injection is blocked") }
        else { (ABSENT,LOW,"No __RESTRICT segment; binary may be susceptible to DYLD_INSERT_LIBRARIES injection") }
    }));
}

fn posture(
    r: &mut SecurityAnalysisResult,
    dangerous: &[DangerousAPIEntry],
    insecure: &[DangerousAPIEntry],
) {
    let findings = [
        &r.pie,
        &r.arc,
        &r.stack_canaries,
        &r.nx_heap,
        &r.nx_stack,
        &r.code_signing,
        &r.encryption,
        &r.restrict_segment,
    ];
    for severity in findings
        .into_iter()
        .filter(|f| f.status != NA)
        .map(|f| f.severity)
        .chain(dangerous.iter().chain(insecure).map(|e| e.severity))
    {
        match severity {
            CRITICAL => r.critical_count += 1,
            HIGH => r.high_count += 1,
            MEDIUM => r.medium_count += 1,
            LOW => r.low_count += 1,
            _ => r.info_count += 1,
        }
        r.total_findings += 1;
    }
    let rating = if r.critical_count >= 2 {
        "Poor"
    } else if r.critical_count == 1 {
        "Concerning"
    } else if r.high_count > 0 {
        "Fair"
    } else {
        "Good"
    };
    copy_text(&mut r.posture_summary, rating.as_bytes());
    let detail = format!("Security posture: {rating}. Findings: {} critical, {} high, {} medium, {} low, {} informational.",
        r.critical_count,r.high_count,r.medium_count,r.low_count,r.info_count);
    copy_text(&mut r.posture_detail, detail.as_bytes());
}

#[no_mangle]
pub unsafe extern "C" fn security_analyze(
    ctx: *mut MachOContext,
    symbols: *mut SymbolTableContext,
    sig: *mut CodeSignatureInfo,
    ent: *mut EntitlementsInfo,
) -> *mut SecurityAnalysisResult {
    let mut result = Box::new(SecurityAnalysisResult::default());
    symbol_table_sort_by_name(symbols);
    protections(&mut result, ctx.as_ref(), symbols, sig.as_ref());
    check_entitlements(&mut result, ent.as_ref());
    let dangerous = imported_apis(symbols, DANGEROUS);
    let insecure = imported_apis(symbols, INSECURE);
    posture(&mut result, &dangerous, &insecure);
    result.dangerous_api_count = dangerous.len() as i32;
    result.dangerous_apis = into_array(dangerous);
    result.insecure_function_count = insecure.len() as i32;
    result.insecure_functions = into_array(insecure);
    Box::into_raw(result)
}
#[no_mangle]
pub unsafe extern "C" fn security_free_result(result: *mut SecurityAnalysisResult) {
    if !result.is_null() {
        let result = Box::from_raw(result);
        drop(take_array(
            result.dangerous_apis,
            result.dangerous_api_count as usize,
        ));
        drop(take_array(
            result.insecure_functions,
            result.insecure_function_count as usize,
        ));
    }
}
#[no_mangle]
pub extern "C" fn security_status_string(status: SecurityStatus) -> *const c_char {
    match status {
        PRESENT => c"Present",
        ABSENT => c"Absent",
        UNCERTAIN => c"Uncertain",
        NA => c"N/A",
        _ => c"Unknown",
    }
    .as_ptr()
}
#[no_mangle]
pub extern "C" fn security_severity_string(severity: SecuritySeverity) -> *const c_char {
    match severity {
        INFO => c"Info",
        LOW => c"Low",
        MEDIUM => c"Medium",
        HIGH => c"High",
        CRITICAL => c"Critical",
        _ => c"Unknown",
    }
    .as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    #[test]
    fn posture_counts_applicable_protections_and_only_imported_apis() {
        let mut ctx = MachOContext::default();
        ctx.header.filetype = 6;
        ctx.header.flags = 0x2_0000;
        let mut entries = [
            SymbolInfo {
                name: c"_system".as_ptr().cast_mut(),
                r#type: SYMBOL_TYPE_SECTION,
                ..Default::default()
            },
            SymbolInfo {
                name: c"_gets".as_ptr().cast_mut(),
                r#type: SYMBOL_TYPE_UNDEFINED,
                ..Default::default()
            },
        ];
        let mut table = SymbolTableContext {
            symbols: entries.as_mut_ptr(),
            symbol_count: 2,
            ..Default::default()
        };
        unsafe {
            let raw = security_analyze(&mut ctx, &mut table, null_mut(), null_mut());
            let out = &*raw;
            assert_eq!(out.pie.status, NA);
            assert_eq!(out.arc.status, NA);
            assert_eq!(out.insecure_function_count, 1);
            assert_eq!(out.dangerous_api_count, 0);
            assert_eq!(out.critical_count, 2);
            assert_eq!(out.total_findings, 7);
            assert_eq!(CStr::from_ptr(out.posture_summary.as_ptr()), c"Poor");
            security_free_result(raw);
        }
    }
}
