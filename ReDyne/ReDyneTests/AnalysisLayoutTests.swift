import UIKit
import XCTest
@testable import ReDyne

final class AnalysisLayoutTests: XCTestCase {
    @MainActor
    func testPseudocodeFitsCompactAndDesktopWidths() async throws {
        let instruction = InstructionModel()
        instruction.address = 0x1000
        instruction.mnemonic = "MOV"
        instruction.operands = "x0, #23"
        let function = FunctionModel()
        function.name = "layout_fixture"
        function.instructions = [instruction]
        let controller = PseudocodeViewController(function: function)
        let host = UIViewController()
        host.addChild(controller)
        host.view.addSubview(controller.view)
        controller.didMove(toParent: host)
        let stats = try XCTUnwrap(controller.view.subviews.compactMap { $0 as? UILabel }.first)
        let code = try XCTUnwrap(controller.view.subviews.compactMap { $0 as? UITextView }.first)
        let ready = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in code.text.contains("0x17;") }, object: nil)
        await fulfillment(of: [ready], timeout: 10)

        for width: CGFloat in [320, 390, 1024] {
            for category: UIContentSizeCategory in [.large, .accessibilityExtraLarge] {
                host.setOverrideTraitCollection(UITraitCollection(preferredContentSizeCategory: category), forChild: controller)
                host.view.frame = CGRect(x: 0, y: 0, width: width, height: 780)
                controller.view.frame = host.view.bounds
                controller.view.layoutIfNeeded()
                let required = stats.sizeThatFits(CGSize(width: stats.bounds.width, height: .greatestFiniteMagnitude))
                XCTAssertLessThanOrEqual(required.height, stats.bounds.height + 1)
                XCTAssertGreaterThanOrEqual(code.frame.minX, 16)
                XCTAssertEqual(stats.frame.minX, code.frame.minX, accuracy: 1)
                XCTAssertEqual(stats.frame.maxX, code.frame.maxX, accuracy: 1)
                XCTAssertLessThanOrEqual(stats.frame.maxY, code.frame.minY)
                XCTAssertGreaterThan(code.frame.height, 100)
                XCTAssertFalse(stats.hasAmbiguousLayout)
                if width == 320 && category == .accessibilityExtraLarge {
                    let renderer = UIGraphicsImageRenderer(bounds: controller.view.bounds)
                    let image = renderer.image { controller.view.layer.render(in: $0.cgContext) }
                    let attachment = XCTAttachment(image: image)
                    attachment.name = "Compact pseudocode at accessibility size"
                    attachment.lifetime = .keepAlways
                    add(attachment)
                }
            }
        }
    }

    @MainActor
    func testClassSummaryFitsAccessibilityText() throws {
        let analysis = ObjCAnalysisResult(classes: [], categories: [], protocols: [])
        let controller = ObjCClassesViewController(objcAnalysis: analysis, filePath: "")
        let host = UIViewController()
        host.addChild(controller)
        host.view.addSubview(controller.view)
        controller.didMove(toParent: host)
        let summary = try XCTUnwrap(controller.view.subviews.flatMap(\.subviews).compactMap { $0 as? UIStackView }.first)
        for width: CGFloat in [320, 390, 1024] {
            for category: UIContentSizeCategory in [.large, .accessibilityExtraLarge] {
                host.setOverrideTraitCollection(UITraitCollection(preferredContentSizeCategory: category), forChild: controller)
                host.view.frame = CGRect(x: 0, y: 0, width: width, height: 780)
                controller.view.frame = host.view.bounds
                controller.view.layoutIfNeeded()
                XCTAssertEqual(summary.axis, category.isAccessibilityCategory ? .vertical : .horizontal)
                for label in summary.arrangedSubviews.compactMap({ $0 as? UILabel }) {
                    let required = label.sizeThatFits(CGSize(width: label.bounds.width, height: .greatestFiniteMagnitude))
                    XCTAssertLessThanOrEqual(required.height, label.bounds.height + 1)
                    XCTAssertTrue(summary.bounds.insetBy(dx: -1, dy: -1).contains(label.frame))
                }
            }
        }
    }
}
