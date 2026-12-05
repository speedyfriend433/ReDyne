import UIKit
import UniformTypeIdentifiers
import SwiftUI
import Combine

@objc class FilePickerViewController: UIViewController {

    // MARK: - SwiftUI File Picker
    private var sceneDelegateWrapper: SceneDelegateWrapper!
    private var swiftUIFilePickerViewController: SwiftUIFilePickerViewController!

    // MARK: - UI Elements
    
    private let tableView: UITableView = {
        let table = UITableView(frame: .zero, style: .insetGrouped)
        table.translatesAutoresizingMaskIntoConstraints = false
        table.register(UITableViewCell.self, forCellReuseIdentifier: "FileCell")
        return table
    }()
    
    private let selectButton: UIButton = {
        var config = UIButton.Configuration.filled()
        config.title = "Select Binary File"
        config.baseBackgroundColor = Constants.Colors.accentColor
        config.baseForegroundColor = .white
        config.cornerStyle = .medium
        config.contentInsets = NSDirectionalEdgeInsets(top: 16, leading: 20, bottom: 16, trailing: 20)
        
        let button = UIButton(configuration: config, primaryAction: nil)
        button.translatesAutoresizingMaskIntoConstraints = false
        return button
    }()
    
    private let infoLabel: UILabel = {
        let label = UILabel()
        label.translatesAutoresizingMaskIntoConstraints = false
        label.text = "Select a dylib or Mach-O binary to decompile"
        label.textAlignment = .center
        label.textColor = .secondaryLabel
        label.font = .systemFont(ofSize: 14)
        label.numberOfLines = 0
        return label
    }()
    
    // MARK: - Properties
    
    private var recentFiles: [String] = []
    
    // MARK: - Properties for Scene Delegate
    private var storedSceneDelegate: SceneDelegate?

    @objc func setSceneDelegate(_ sceneDelegate: SceneDelegate) {
        print("setSceneDelegate called with sceneDelegate: \(sceneDelegate)")
        storedSceneDelegate = sceneDelegate
    }

    override func viewDidLoad() {
        super.viewDidLoad()

        title = "ReDyne"
        view.backgroundColor = Constants.Colors.primaryBackground

        if let sceneDelegate = storedSceneDelegate {
            print("Initializing SwiftUI file picker with scene delegate")
            sceneDelegateWrapper = SceneDelegateWrapper(sceneDelegate: sceneDelegate)
            swiftUIFilePickerViewController = SwiftUIFilePickerViewController(
                sceneDelegateWrapper: sceneDelegateWrapper,
                onFileSelected: { [weak self] url in
                    print("📁 SwiftUI file selected: \(url)")
                    self?.processFile(at: url)
                }
            )
            print("SwiftUI file picker initialized successfully")
        } else {
            print("No scene delegate available for SwiftUI file picker")
        }

        setupUI()
        setupActions()
        setupDragAndDrop()
        loadRecentFiles()
        configureFilePickerMode()
        setupShareNotificationObserver()

        navigationItem.rightBarButtonItem = UIBarButtonItem(
            image: UIImage(systemName: "gear"),
            style: .plain,
            target: self,
            action: #selector(showSettings)
        )
    }

    deinit {
        NotificationCenter.default.removeObserver(self)
    }

    // MARK: - Share Sheet Support

    private func setupShareNotificationObserver() {
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(handleOpenFileFromShare(_:)),
            name: NSNotification.Name("ReDyneOpenFileFromShareNotification"),
            object: nil
        )
    }

    @objc private func handleOpenFileFromShare(_ notification: Notification) {
        guard let fileURL = notification.userInfo?["fileURL"] as? URL else {
            print("⚠️ Share notification received but no fileURL found")
            return
        }

        print("📦 Opening shared file: \(fileURL.lastPathComponent)")

        // Pop to root first if we're deep in the navigation stack
        navigationController?.popToRootViewController(animated: false)

        // Process the file
        processFile(at: fileURL)
    }
    
    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        presentOnboardingIfNeeded()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        loadRecentFiles()
        updateInfoLabel()
    }

    // MARK: - Onboarding

    private func presentOnboardingIfNeeded() {
        guard !UserDefaults.standard.bool(forKey: Constants.UserDefaultsKeys.hasCompletedOnboarding) else { return }

        let onboarding = OnboardingViewController()
        onboarding.modalPresentationStyle = .fullScreen
        onboarding.onComplete = { [weak self] trySample in
            UserDefaults.standard.set(true, forKey: Constants.UserDefaultsKeys.hasCompletedOnboarding)
            if trySample {
                self?.openSampleBinary()
            }
        }
        present(onboarding, animated: false)
    }

    private func openSampleBinary() {
        // Look for a sample Mach-O binary in the app bundle
        if let sampleURL = Bundle.main.url(forResource: "sample", withExtension: nil)
            ?? Bundle.main.url(forResource: "sample", withExtension: "dylib")
            ?? Bundle.main.url(forResource: "sample_binary", withExtension: nil) {

            // Copy to a temp directory so we have write access
            let tempDir = FileManager.default.temporaryDirectory
                .appendingPathComponent(Constants.File.tempDirectoryName, isDirectory: true)
            try? FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)

            let destination = tempDir.appendingPathComponent(sampleURL.lastPathComponent)
            try? FileManager.default.removeItem(at: destination)

            do {
                try FileManager.default.copyItem(at: sampleURL, to: destination)
                processFile(at: destination)
            } catch {
                ErrorHandler.showError(ReDyneError.invalidFile, in: self)
            }
        } else {
            let alert = UIAlertController(
                title: "Sample Binary Not Available",
                message: "Sample binary not included in this build. Use the file picker to import a Mach-O binary.",
                preferredStyle: .alert
            )
            alert.addAction(UIAlertAction(title: "OK", style: .default))
            present(alert, animated: true)
        }
    }
    
    private func updateInfoLabel() {
        let mode = UserDefaults.standard.useLegacyFilePicker ? "Legacy (Enhanced)" : "Modern"
        infoLabel.text = "Select a dylib or Mach-O binary to decompile\n💡 Tip: You can drag & drop files here!\n\n File Picker Mode: \(mode)"
    }

    private func configureFilePickerMode() {
        if UserDefaults.standard.useLegacyFilePicker {
            EnhancedFilePicker.enable()
        } else {
            EnhancedFilePicker.disable()
        }

        #if DEBUG
        Constants.logFilePickerMode()
        #endif
    }
    
    // MARK: - Setup
    
    private func setupUI() {
        view.addSubview(tableView)
        view.addSubview(selectButton)
        view.addSubview(infoLabel)
        
        tableView.delegate = self
        tableView.dataSource = self
        
        NSLayoutConstraint.activate([
            tableView.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            tableView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            tableView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            tableView.bottomAnchor.constraint(equalTo: selectButton.topAnchor, constant: -20),
            
            selectButton.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 20),
            selectButton.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -20),
            selectButton.bottomAnchor.constraint(equalTo: infoLabel.topAnchor, constant: -12),
            selectButton.heightAnchor.constraint(greaterThanOrEqualToConstant: 50),
            
            infoLabel.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 20),
            infoLabel.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -20),
            infoLabel.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -20)
        ])
    }
    
    private func setupActions() {
        selectButton.addTarget(self, action: #selector(selectFile), for: .touchUpInside)
    }
    
    private func setupDragAndDrop() {
        let dropInteraction = UIDropInteraction(delegate: self)
        view.addInteraction(dropInteraction)
        
        selectButton.isUserInteractionEnabled = true
    }
    
    private func loadRecentFiles() {
        recentFiles = UserDefaults.standard.getRecentFiles()
        tableView.reloadData()
    }
    
    // MARK: - Actions
    
    @objc private func selectFile() {
        if UserDefaults.standard.useLegacyFilePicker {
            print("Presenting SwiftUI file picker (Legacy mode)")
            if swiftUIFilePickerViewController != nil {
                swiftUIFilePickerViewController.presentFilePicker()
            } else {
                print("SwiftUI file picker not initialized")
                fallbackToUIKitPicker()
            }
        } else {
            print("Presenting UIKit file picker (Modern mode)")
            let contentTypes = Constants.FileTypes.binaryUTTypes()
            let documentPicker = UIDocumentPickerViewController(forOpeningContentTypes: contentTypes)
            documentPicker.delegate = self
            documentPicker.allowsMultipleSelection = false
            documentPicker.shouldShowFileExtensions = true
            present(documentPicker, animated: true)
        }
    }

    private func fallbackToUIKitPicker() {
        print("Falling back to UIKit picker")
        let contentTypes = Constants.FileTypes.binaryUTTypes()
        let documentPicker = UIDocumentPickerViewController(forOpeningContentTypes: contentTypes)
        documentPicker.delegate = self
        documentPicker.allowsMultipleSelection = false
        documentPicker.shouldShowFileExtensions = true
        present(documentPicker, animated: true)
    }
    
    @objc private func showSettings() {
        let alert = UIAlertController(title: "Settings", message: nil, preferredStyle: .actionSheet)
        let currentMode = UserDefaults.standard.useLegacyFilePicker
        let pickerTitle = currentMode ? "✓ Use Legacy File Picker (Two-Tap)" : "Use Legacy File Picker (Two-Tap)"
        alert.addAction(UIAlertAction(title: pickerTitle, style: .default) { [weak self] _ in
            self?.toggleFilePickerStyle()
        })
        
        alert.addAction(UIAlertAction(title: "Clear Recent Files", style: .destructive) { [weak self] _ in
            self?.clearRecentFiles()
        })
        
        alert.addAction(UIAlertAction(title: "About ReDyne", style: .default) { [weak self] _ in
            self?.showAbout()
        })
        
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        
        if let popover = alert.popoverPresentationController {
            popover.barButtonItem = navigationItem.rightBarButtonItem
        }
        
        present(alert, animated: true)
    }
    
    private func toggleFilePickerStyle() {
        let isLegacy = UserDefaults.standard.useLegacyFilePicker
        UserDefaults.standard.useLegacyFilePicker = !isLegacy

        configureFilePickerMode()

        let newMode = !isLegacy ? "Legacy (Enhanced)" : "Modern"
        let message = "File picker changed to \(newMode) mode.\n\nLegacy mode: Enhanced file access with broader compatibility.\nModern mode: Standard iOS file picker."

        let alert = UIAlertController(
            title: "File Picker Updated",
            message: message,
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: "OK", style: .default) { [weak self] _ in
            self?.updateInfoLabel()
        })
        present(alert, animated: true)
    }
    
    private func clearRecentFiles() {
        UserDefaults.standard.clearRecentFiles()
        loadRecentFiles()
    }
    
    private func showAbout() {
        let alert = UIAlertController(
            title: "ReDyne",
            message: "A sophisticated dylib decompiler for iOS.\n\nVersion 1.0\n\nDeep Mach-O parsing, ARM64/x86_64 disassembly, control flow analysis, and pseudocode generation. (later)",
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: "OK", style: .default))
        present(alert, animated: true)
    }
    
    // MARK: - File Processing
    
    private func processFile(at url: URL, addToRecent: Bool = true, recentIndex: IndexPath? = nil) {
        let access = BinaryFileAccess(url)
        do {
            let size = try access.readableSize()
            guard size <= Constants.File.maxFileSize else {
                throw ReDyneError.fileTooLarge(size: size, limit: Constants.File.maxFileSize)
            }
        } catch let error as CocoaError where error.code == .fileReadNoPermission || error.code == .fileWriteNoPermission {
            ErrorHandler.showError(ReDyneError.fileAccessDenied, in: self)
            return
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {
            if let recentIndex {
                showFileNotFoundAlert(at: recentIndex)
            } else {
                ErrorHandler.showError(error, in: self)
            }
            return
        } catch {
            ErrorHandler.showError(error, in: self)
            return
        }

        if addToRecent || recentIndex != nil {
            let key = recentIndex.map { recentFiles[$0.row] } ?? url.path
            do {
                // Replacing the bookmark also refreshes stale and legacy bookmarks.
                UserDefaults.standard.saveFileBookmark(try access.bookmark(), for: key)
            } catch {
                ErrorHandler.log(error)
            }
        }
        if addToRecent {
            UserDefaults.standard.addRecentFile(url.path)
            loadRecentFiles()
        }

        let decompileVC = DecompileViewController(fileAccess: access)
        navigationController?.pushViewController(decompileVC, animated: true)
    }
}

// MARK: - UITableViewDataSource

extension FilePickerViewController: UITableViewDataSource {
    
    func numberOfSections(in tableView: UITableView) -> Int {
        return 1
    }
    
    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        return recentFiles.isEmpty ? 1 : recentFiles.count
    }
    
    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = tableView.dequeueReusableCell(withIdentifier: "FileCell", for: indexPath)
        cell.accessoryType = .disclosureIndicator
        
        if recentFiles.isEmpty {
            cell.textLabel?.text = "No recent files"
            cell.textLabel?.textColor = .secondaryLabel
            cell.selectionStyle = .none
            cell.accessoryType = .none
        } else {
            let path = recentFiles[indexPath.row]
            cell.textLabel?.text = (path as NSString).lastPathComponent
            cell.detailTextLabel?.text = path
            cell.textLabel?.textColor = .label
            cell.selectionStyle = .default
        }
        
        return cell
    }
    
    func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
        return "Recent Files"
    }
}

// MARK: - UITableViewDelegate

extension FilePickerViewController: UITableViewDelegate {
    
    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        tableView.deselectRow(at: indexPath, animated: true)
        
        guard !recentFiles.isEmpty else { return }
        
        let path = recentFiles[indexPath.row]
        
        let bookmark = UserDefaults.standard.getFileBookmark(for: path)
        let url = bookmark.flatMap { try? BinaryFileAccess.resolveBookmark($0) } ?? URL(fileURLWithPath: path)
        processFile(at: url, addToRecent: false, recentIndex: indexPath)
    }
    
    private func showFileNotFoundAlert(at indexPath: IndexPath) {
        let alert = UIAlertController(
            title: "File Not Found",
            message: "The selected file no longer exists.",
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: "Remove from Recent", style: .destructive) { [weak self] _ in
            guard let self = self else { return }
            let path = self.recentFiles[indexPath.row]
            self.recentFiles.remove(at: indexPath.row)
            UserDefaults.standard.set(self.recentFiles, forKey: Constants.UserDefaultsKeys.recentFiles)
            
            UserDefaults.standard.removeFileBookmark(for: path)
            
            self.tableView.reloadData()
        })
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        present(alert, animated: true)
    }
    
    func tableView(_ tableView: UITableView, commit editingStyle: UITableViewCell.EditingStyle, forRowAt indexPath: IndexPath) {
        if editingStyle == .delete && !recentFiles.isEmpty {
            let path = recentFiles[indexPath.row]
            recentFiles.remove(at: indexPath.row)
            UserDefaults.standard.set(recentFiles, forKey: Constants.UserDefaultsKeys.recentFiles)
            
            UserDefaults.standard.removeFileBookmark(for: path)
            
            if recentFiles.isEmpty {
                tableView.reloadData()
            } else {
                tableView.deleteRows(at: [indexPath], with: .fade)
            }
        }
    }
}

// MARK: - UIDocumentPickerDelegate

extension FilePickerViewController: UIDocumentPickerDelegate {
    
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first else { return }
        
        handlePickerSelection(url)
    }
    
    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    }
    
    private func showOpenConfirmation(for url: URL) {
        let fileName = url.lastPathComponent
        let fileSize = getFileSize(at: url)
        
        let alert = UIAlertController(
            title: "Open File?",
            message: "File: \(fileName)\nSize: \(fileSize)\n\nThis will start analyzing the binary. Continue?",
            preferredStyle: .alert
        )
        
        alert.addAction(UIAlertAction(title: "Open", style: .default) { [weak self] _ in
            self?.processFile(at: url)
        })
        
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        
        present(alert, animated: true)
    }
    
    private func handlePickerSelection(_ url: URL) {
        #if !targetEnvironment(macCatalyst)
        if !UserDefaults.standard.useLegacyFilePicker {
            showOpenConfirmation(for: url)
            return
        }
        #endif
        processFile(at: url)
    }

    private func getFileSize(at url: URL) -> String {
        guard let size = try? BinaryFileAccess(url).readableSize() else { return "Unknown" }
        return ByteCountFormatter.string(fromByteCount: size, countStyle: .file)
    }

}

// MARK: - SwiftUI File Picker Controller

class SwiftUIFilePickerViewController {
    private var sceneDelegateWrapper: SceneDelegateWrapper
    private var onFileSelected: (URL) -> Void

    init(sceneDelegateWrapper: SceneDelegateWrapper, onFileSelected: @escaping (URL) -> Void) {
        self.sceneDelegateWrapper = sceneDelegateWrapper
        self.onFileSelected = onFileSelected
    }

    func presentFilePicker() {
        print("SwiftUIFilePickerViewController.presentFilePicker() called")
        
        let contentTypes = [UTType.item, UTType.folder]
        let documentPicker = UIDocumentPickerViewController(forOpeningContentTypes: contentTypes, asCopy: true)
        documentPicker.allowsMultipleSelection = false
        documentPicker.shouldShowFileExtensions = true
        
        let delegate = DocumentPickerDelegate { [weak self] urls in
            print("Document picker callback with \(urls.count) URLs")
            guard let self = self, let url = urls.first else {
                print("No URLs or self is nil")
                return
            }
            self.onFileSelected(url)
        }
        documentPicker.delegate = delegate
        
        objc_setAssociatedObject(documentPicker, "delegate", delegate, .OBJC_ASSOCIATION_RETAIN)
        
        if let rootVC = sceneDelegateWrapper.sceneDelegate?.window.rootViewController {
            print("Presenting document picker directly")
            rootVC.present(documentPicker, animated: true)
        } else {
            print("No root view controller available")
        }
    }
}

private class DocumentPickerDelegate: NSObject, UIDocumentPickerDelegate {
    private let onPick: ([URL]) -> Void
    
    init(onPick: @escaping ([URL]) -> Void) {
        self.onPick = onPick
    }
    
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        onPick(urls)
    }
    
    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        print("Document picker cancelled")
    }
}

// MARK: - SwiftUI File Picker View

struct SwiftUIFilePickerView: View {
    @ObservedObject var sceneDelegateWrapper: SceneDelegateWrapper
    @State private var isPresented = false

    var onFileSelected: ([URL]) -> Void

    var body: some View {
        Color.clear
            .documentPicker(
                isPresented: $isPresented,
                types: [UTType.item, UTType.folder],
                multiple: false,
                sceneDelegateWrapper: sceneDelegateWrapper,
                onPick: onFileSelected
            )
            .onAppear {
                print("SwiftUIFilePickerView appeared, triggering presentation")
                DispatchQueue.main.async {
                    print("Setting isPresented = true")
                    isPresented = true
                }
            }
    }
}

// MARK: - UIDropInteractionDelegate

extension FilePickerViewController: UIDropInteractionDelegate {
    
    func dropInteraction(_ interaction: UIDropInteraction, canHandle session: UIDropSession) -> Bool {
        return session.hasItemsConforming(toTypeIdentifiers: [
            "public.file-url",
            "public.url",
            "public.data"
        ])
    }
    
    func dropInteraction(_ interaction: UIDropInteraction, sessionDidUpdate session: UIDropSession) -> UIDropProposal {
        return UIDropProposal(operation: .copy)
    }
    
    func dropInteraction(_ interaction: UIDropInteraction, performDrop session: UIDropSession) {
        session.loadObjects(ofClass: URL.self) { [weak self] urls in
            guard let self = self,
                  let url = urls.first as? URL else { return }
            
            DispatchQueue.main.async {
                self.handlePickerSelection(url)
            }
        }
    }
    
    func dropInteraction(_ interaction: UIDropInteraction, sessionDidEnter session: UIDropSession) {
        UIView.animate(withDuration: 0.2) {
            self.selectButton.alpha = 0.7
            self.selectButton.transform = CGAffineTransform(scaleX: 1.05, y: 1.05)
        }
    }
    
    func dropInteraction(_ interaction: UIDropInteraction, sessionDidExit session: UIDropSession) {
        UIView.animate(withDuration: 0.2) {
            self.selectButton.alpha = 1.0
            self.selectButton.transform = .identity
        }
    }
    
    func dropInteraction(_ interaction: UIDropInteraction, sessionDidEnd session: UIDropSession) {
        UIView.animate(withDuration: 0.2) {
            self.selectButton.alpha = 1.0
            self.selectButton.transform = .identity
        }
    }
}


