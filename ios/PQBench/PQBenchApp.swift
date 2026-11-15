import Combine
import SwiftUI

@main
struct PQBenchApp: App {
    var body: some Scene {
        WindowGroup {
            ContentView()
        }
    }
}

struct ContentView: View {
    @StateObject private var runner = BenchRunner()
    @State private var lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("PQ Bench").font(.title2.bold())
            Text(runner.status).font(.callout)
            if lowPower {
                Text("Low Power Mode is on. Turn it off in Settings → Battery.")
                    .font(.callout)
                    .foregroundStyle(.red)
            }
            HStack {
                Button("Run") { runner.start() }
                    .buttonStyle(.borderedProminent)
                    .disabled(runner.running)
                if !runner.running && !runner.output.isEmpty {
                    Button("Copy output") { UIPasteboard.general.string = runner.output }
                        .buttonStyle(.bordered)
                }
            }
            if !runner.summary.isEmpty {
                Text(runner.summary)
                    .font(.system(size: 11, design: .monospaced))
                    .textSelection(.enabled)
            }
            ScrollView([.vertical, .horizontal]) {
                Text(runner.output)
                    .font(.system(size: 10, design: .monospaced))
                    .textSelection(.enabled)
            }
        }
        .padding()
        .onReceive(
            NotificationCenter.default
                .publisher(for: .NSProcessInfoPowerStateDidChange)
                .receive(on: DispatchQueue.main)
        ) { _ in
            lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
        }
    }
}
