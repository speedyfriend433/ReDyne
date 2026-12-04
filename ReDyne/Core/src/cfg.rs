//! Basic blocks and control-flow analysis for a selected function.
use crate::abi::*;
use crate::disasm::instructions;
use crate::ffi::{into_array, take_array, view};
use std::ffi::{c_char, c_void};
use std::{fmt::Write, mem, ptr};
extern "C" {
    fn fwrite(p: *const c_void, size: usize, count: usize, file: *mut c_void) -> usize;
}

#[repr(C)]
struct Graph {
    header: CFGContext,
    blocks: Vec<BasicBlock>,
    exits: Vec<*mut BasicBlock>,
}
impl Graph {
    fn sync(&mut self) {
        self.header.block_count = self.blocks.len() as u32;
        self.header.block_capacity = self.blocks.capacity() as u32;
        self.header.blocks = self.blocks.as_mut_ptr();
        self.header.exit_blocks = if self.exits.is_empty() {
            ptr::null_mut()
        } else {
            self.exits.as_mut_ptr()
        };
        self.header.exit_block_count = self.exits.len() as u32;
    }
}
impl Drop for Graph {
    fn drop(&mut self) {
        for b in &self.blocks {
            unsafe {
                drop(take_array(b.successors, b.successor_count as usize));
                drop(take_array(
                    b.successor_edge_types,
                    b.successor_count as usize,
                ));
                drop(take_array(b.predecessors, b.predecessor_count as usize));
            }
        }
    }
}
#[no_mangle]
pub extern "C" fn cfg_edge_type_string(t: EdgeType) -> *const c_char {
    let value: &[u8] = match t {
        EDGE_UNCONDITIONAL => b"Unconditional\0",
        EDGE_CONDITIONAL_TRUE => b"True\0",
        EDGE_CONDITIONAL_FALSE => b"False\0",
        EDGE_CALL => b"Call\0",
        EDGE_RETURN => b"Return\0",
        _ => b"Unknown\0",
    };
    value.as_ptr().cast()
}
fn graph(d: *mut DisassemblyContext) -> Graph {
    Graph {
        header: CFGContext {
            disasm_ctx: d,
            ..Default::default()
        },
        blocks: Vec::new(),
        exits: Vec::new(),
    }
}
#[no_mangle]
pub extern "C" fn cfg_create(d: *mut DisassemblyContext) -> *mut CFGContext {
    if d.is_null() {
        ptr::null_mut()
    } else {
        let mut g = graph(d);
        // The C API exposes block pointers. Preserve the original 256-block initial allocation.
        if g.blocks.try_reserve_exact(256).is_err() {
            return ptr::null_mut();
        }
        g.sync();
        Box::into_raw(Box::new(g)).cast()
    }
}
#[no_mangle]
pub unsafe extern "C" fn cfg_free(c: *mut CFGContext) {
    if !c.is_null() {
        drop(Box::from_raw(c.cast::<Graph>()));
    }
}
#[no_mangle]
pub unsafe extern "C" fn cfg_add_block(
    c: *mut CFGContext,
    start: u64,
    end: u64,
) -> *mut BasicBlock {
    let Some(g) = c.cast::<Graph>().as_mut() else {
        return ptr::null_mut();
    };
    if start >= end || g.blocks.len() >= u32::MAX as usize {
        return ptr::null_mut();
    }
    let old = g.blocks.as_ptr() as usize;
    let n = g.blocks.len();
    if g.blocks.try_reserve(1).is_err() {
        return ptr::null_mut();
    }
    let new = g.blocks.as_mut_ptr();
    if old != new as usize {
        let remap = |p: *mut BasicBlock| {
            let delta = (p as usize).wrapping_sub(old);
            if delta < mem::size_of::<BasicBlock>() * n {
                new.add(delta / mem::size_of::<BasicBlock>())
            } else {
                p
            }
        };
        for b in &mut g.blocks {
            for j in 0..b.successor_count as usize {
                let p = b.successors.add(j);
                *p = remap(*p);
            }
            for j in 0..b.predecessor_count as usize {
                let p = b.predecessors.add(j);
                *p = remap(*p);
            }
            b.immediate_dominator = remap(b.immediate_dominator);
        }
        g.header.entry_block = remap(g.header.entry_block);
        for p in &mut g.exits {
            *p = remap(*p);
        }
    }
    g.blocks.push(BasicBlock {
        start_address: start,
        end_address: end,
        ..Default::default()
    });
    g.sync();
    new.add(n)
}
#[no_mangle]
pub unsafe extern "C" fn cfg_add_edge(
    from: *mut BasicBlock,
    to: *mut BasicBlock,
    kind: EdgeType,
) -> bool {
    if from.is_null() || to.is_null() {
        return false;
    }
    let a = (*from).successor_count as usize;
    let b = (*to).predecessor_count as usize;
    if a == u32::MAX as usize || b == u32::MAX as usize {
        return false;
    }
    let mut succ = take_array((*from).successors, a).into_vec();
    let mut edge = take_array((*from).successor_edge_types, a).into_vec();
    let mut pred = take_array((*to).predecessors, b).into_vec();
    succ.push(to);
    edge.push(kind);
    pred.push(from);
    (*from).successors = into_array(succ);
    (*from).successor_edge_types = into_array(edge);
    (*to).predecessors = into_array(pred);
    (*from).successor_count += 1;
    (*to).predecessor_count += 1;
    true
}
#[no_mangle]
pub unsafe extern "C" fn cfg_find_block(c: *mut CFGContext, address: u64) -> *mut BasicBlock {
    let Some(c) = c.as_ref() else {
        return ptr::null_mut();
    };
    let bs = view(c.blocks, c.block_count as usize);
    bs.partition_point(|b| b.start_address <= address)
        .checked_sub(1)
        .filter(|i| address < bs[*i].end_address)
        .map(|i| c.blocks.add(i))
        .unwrap_or(ptr::null_mut())
}
#[no_mangle]
pub unsafe extern "C" fn cfg_build_function(c: *mut CFGContext, start: u64, end: u64) -> bool {
    let Some(old) = c.cast::<Graph>().as_mut() else {
        return false;
    };
    if start >= end {
        return false;
    }
    let ins = instructions(old.header.disasm_ctx);
    let first = ins.partition_point(|i| i.address < start);
    let last = ins.partition_point(|i| i.address < end);
    if first >= last {
        return false;
    }
    let mut g = graph(old.header.disasm_ctx);
    g.header.function_start = start;
    g.header.function_end = end;
    let mut leaders = vec![false; last - first + 1];
    leaders[0] = true;
    leaders[last - first] = true;
    for (idx, i) in ins[first..last].iter().enumerate() {
        if i.branch_type == BRANCH_NONE {
            continue;
        }
        leaders[idx + 1] = true;
        if i.has_branch_target {
            if let Ok(t) = ins[first..last].binary_search_by_key(&i.branch_target, |v| v.address) {
                leaders[t] = true;
            }
        }
    }
    let mut previous = first;
    for (idx, &leader) in leaders.iter().enumerate().skip(1) {
        if leader {
            let hi = first + idx;
            g.blocks.push(BasicBlock {
                start_address: ins[previous].address,
                end_address: ins[hi - 1]
                    .address
                    .saturating_add(ins[hi - 1].length as u64)
                    .min(end),
                instruction_start: previous as u32,
                instruction_count: (hi - previous) as u32,
                is_entry: previous == first,
                ..Default::default()
            });
            previous = hi;
        }
    }
    let n = g.blocks.len();
    let base = g.blocks.as_mut_ptr();
    let mut predecessors = vec![Vec::new(); n];
    for index in 0..n {
        let b = &g.blocks[index];
        let i = &ins[(b.instruction_start + b.instruction_count - 1) as usize];
        let mut successors = Vec::new();
        let mut kinds = Vec::new();
        let mut edge = |dest: usize, kind| {
            predecessors[dest].push(base.add(index));
            successors.push(base.add(dest));
            kinds.push(kind);
        };
        if i.has_branch_target {
            if let Ok(dest) = g
                .blocks
                .binary_search_by_key(&i.branch_target, |b| b.start_address)
            {
                edge(
                    dest,
                    match i.branch_type {
                        BRANCH_CALL => EDGE_CALL,
                        BRANCH_CONDITIONAL => EDGE_CONDITIONAL_TRUE,
                        _ => EDGE_UNCONDITIONAL,
                    },
                );
            }
        }
        if index + 1 < n
            && matches!(
                i.branch_type,
                BRANCH_NONE | BRANCH_CALL | BRANCH_CONDITIONAL
            )
        {
            edge(
                index + 1,
                if i.branch_type == BRANCH_CONDITIONAL {
                    EDGE_CONDITIONAL_FALSE
                } else {
                    EDGE_UNCONDITIONAL
                },
            );
        }
        let b = &mut g.blocks[index];
        b.is_exit = successors.is_empty();
        if b.is_exit {
            g.exits.push(base.add(index));
        }
        b.successor_count = successors.len() as u32;
        b.successors = into_array(successors);
        b.successor_edge_types = into_array(kinds);
    }
    for (b, pred) in g.blocks.iter_mut().zip(predecessors) {
        b.predecessor_count = pred.len() as u32;
        b.predecessors = into_array(pred);
    }
    g.header.entry_block = base;
    g.sync();
    *old = g;
    true
}
#[no_mangle]
pub unsafe extern "C" fn cfg_build_all(c: *mut CFGContext) -> u32 {
    let Some(ctx) = c.as_ref() else { return 0 };
    let Some(d) = ctx.disasm_ctx.as_ref() else {
        return 0;
    };
    let start = d.code_base_addr;
    let end = start.saturating_add(d.code_size);
    if cfg_build_function(c, start, end) {
        (*c).block_count
    } else {
        0
    }
}
fn index(base: usize, p: *mut BasicBlock, n: usize) -> Option<usize> {
    let diff = (p as usize).checked_sub(base)?;
    let size = mem::size_of::<BasicBlock>();
    (diff % size == 0 && diff / size < n).then_some(diff / size)
}
#[no_mangle]
pub unsafe extern "C" fn cfg_compute_dominance(c: *mut CFGContext) -> bool {
    let Some(g) = c.cast::<Graph>().as_mut() else {
        return false;
    };
    let n = g.blocks.len();
    if n == 0 {
        return false;
    }
    let base = g.blocks.as_mut_ptr();
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    // Iterative depth-first walk avoids recursion on long linear functions.
    let mut stack = vec![(0usize, false)];
    while let Some((i, done)) = stack.pop() {
        if done {
            order.push(i);
            continue;
        }
        if seen[i] {
            continue;
        }
        seen[i] = true;
        stack.push((i, true));
        let b = &g.blocks[i];
        for &p in view(b.successors, b.successor_count as usize) {
            if let Some(s) = index(base as usize, p, n) {
                if !seen[s] {
                    stack.push((s, false));
                }
            }
        }
    }
    order.reverse();
    let mut rank = vec![usize::MAX; n];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }
    let mut dom = vec![usize::MAX; n];
    dom[0] = 0;
    loop {
        let mut changed = false;
        for &i in order.iter().skip(1) {
            let b = &g.blocks[i];
            let mut common = usize::MAX;
            for &p in view(b.predecessors, b.predecessor_count as usize) {
                let Some(mut j) = index(base as usize, p, n) else {
                    continue;
                };
                if dom[j] == usize::MAX {
                    continue;
                }
                if common == usize::MAX {
                    common = j;
                    continue;
                }
                while common != j {
                    if rank[common] > rank[j] {
                        common = dom[common];
                    } else {
                        j = dom[j];
                    }
                }
            }
            if dom[i] != common {
                dom[i] = common;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for b in &mut g.blocks {
        b.immediate_dominator = ptr::null_mut();
        b.dom_level = 0;
    }
    for &i in order.iter().skip(1) {
        if dom[i] != usize::MAX {
            g.blocks[i].immediate_dominator = base.add(dom[i]);
            g.blocks[i].dom_level = g.blocks[dom[i]].dom_level + 1;
        }
    }
    true
}
#[no_mangle]
pub unsafe extern "C" fn cfg_detect_loops(c: *mut CFGContext) -> u32 {
    if !cfg_compute_dominance(c) {
        return 0;
    }
    let g = &mut *c.cast::<Graph>();
    let n = g.blocks.len();
    let base = g.blocks.as_mut_ptr();
    let mut headers = vec![false; n];
    let mut count = 0;
    for i in 0..n {
        for &target in view(g.blocks[i].successors, g.blocks[i].successor_count as usize) {
            let Some(t) = index(base as usize, target, n) else {
                continue;
            };
            let mut p = base.add(i);
            while !p.is_null() && (*p).dom_level >= g.blocks[t].dom_level {
                if p == target {
                    headers[t] = true;
                    count += 1;
                    break;
                }
                p = (*p).immediate_dominator;
            }
        }
    }
    for (b, header) in g.blocks.iter_mut().zip(headers) {
        b.is_loop_header = header;
    }
    count
}
#[no_mangle]
pub unsafe extern "C" fn cfg_export_dot(c: *mut CFGContext, file: *mut c_void) -> bool {
    let Some(c) = c.as_ref() else { return false };
    if file.is_null() {
        return false;
    }
    let blocks = view(c.blocks, c.block_count as usize);
    let mut out = String::from("digraph CFG {\n  node [shape=box];\n\n");
    for (i, b) in blocks.iter().enumerate() {
        let _ = write!(
            out,
            "  bb_{i} [label=\"BB {i}\\n0x{:x} - 0x{:x}\"",
            b.start_address, b.end_address
        );
        if b.is_entry {
            out.push_str(" color=green");
        }
        if b.is_exit {
            out.push_str(" color=red");
        }
        if b.is_loop_header {
            out.push_str(" style=bold");
        }
        out.push_str("];\n");
    }
    for (i, b) in blocks.iter().enumerate() {
        let succ = view(b.successors, b.successor_count as usize);
        let kinds = view(b.successor_edge_types, b.successor_count as usize);
        for (&p, &kind) in succ.iter().zip(kinds) {
            if let Some(target) = index(c.blocks as usize, p, blocks.len()) {
                let label = match kind {
                    EDGE_CONDITIONAL_TRUE => " [label=\"T\" color=green]",
                    EDGE_CONDITIONAL_FALSE => " [label=\"F\" color=red]",
                    EDGE_CALL => " [label=\"call\" style=dashed]",
                    _ => "",
                };
                let _ = writeln!(out, "  bb_{i} -> bb_{target}{label};");
            }
        }
    }
    out.push_str("}\n");
    fwrite(out.as_ptr().cast(), 1, out.len(), file) == out.len()
}
