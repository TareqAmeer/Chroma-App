import SwiftUI

@main
struct HostApp: App {
    @StateObject private var checks = Checks()
    var body: some Scene {
        WindowGroup {
            ScrollView {
                VStack(alignment: .leading) {
                    Text(checks.status).accessibilityIdentifier("status")
                    Text(checks.log).font(.caption2).accessibilityIdentifier("log")
                }
            }
            .task { await checks.run() }
        }
    }
}
