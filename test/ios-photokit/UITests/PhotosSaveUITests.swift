import XCTest

// The checks run inside the host app (Host/Checks.swift). This only answers the "Allow … to modify this photo?"
// prompts Photos shows for every edit and revert, and reads the result.
final class PhotosSaveUITests: XCTestCase {
    func testEditsSaveAndRevert() {
        let app = XCUIApplication()
        let system = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        app.launch()
        let status = app.staticTexts["status"]
        XCTAssertTrue(status.waitForExistence(timeout: 30))
        let deadline = Date().addingTimeInterval(420)
        while Date() < deadline && !status.label.hasPrefix("DONE") {
            for owner in [system, app] {
                for title in ["Allow Full Access", "Allow Access to All Photos", "Modify", "Allow", "Revert", "OK"] {
                    let button = owner.alerts.buttons[title]
                    if button.exists { button.tap(); break }
                }
            }
            Thread.sleep(forTimeInterval: 0.5)
        }
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.lifetime = .keepAlways
        add(shot)
        let log = app.staticTexts["log"].label
        print("PHOTOKIT RESULTS\n\(log)\nPHOTOKIT END")
        XCTAssertEqual(status.label, "DONE 0 failed", log)
    }
}
