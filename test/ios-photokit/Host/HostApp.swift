import SwiftUI

@main
struct HostApp: App {
    @StateObject private var checks = Checks()
    var body: some Scene {
        WindowGroup {
            ScrollView {
                VStack(alignment: .leading) {
                    Text(checks.status).font(.headline)
                    Text(checks.log).font(.caption2)
                }
            }
            .task { await checks.run() }
        }
    }
}
