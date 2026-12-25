import XCTest

// The checks run inside the host app (Host/Checks.swift). This only answers the "Allow … to modify this photo?"
// prompts Photos shows for every edit and revert, and reads the result from the host's log file. It never touches the
// host app itself: XCUITest waits for an app to go idle before each query, and a rendering web view never does.
final class PhotosSaveUITests: XCTestCase {
    func testEditsSaveAndRevert() {
        let system = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        FileManager.default.createFile(atPath: "/tmp/photokit-go", contents: nil) // the workflow launches the host app
        let deadline = Date().addingTimeInterval(480)
        var last = ""
        while Date() < deadline && !last.hasPrefix("DONE") {
            for title in ["Allow Full Access", "Allow Access to All Photos", "Modify", "Allow", "Revert", "OK"] {
                let button = system.alerts.buttons[title]
                if button.exists { button.tap(); break }
            }
            Thread.sleep(forTimeInterval: 0.5)
            let log = (try? String(contentsOfFile: "/tmp/photokit-results.log", encoding: .utf8)) ?? ""
            last = log.split(separator: "\n").last.map(String.init) ?? ""
        }
        XCTAssertEqual(last, "DONE 0 failed")
    }
}
