import Foundation
import SwiftUI
import UIKit

/// Runs the two Rust benchmarks, one after the other, and collects what they print.
///
/// The benchmarks print to stdout, so stdout is pointed into a pipe while they run. What comes
/// out of the pipe is shown on screen, echoed to the original stdout, and saved to
/// `Documents/run-<UTC time>/output.txt`. The run conditions are saved to `meta.txt` beside it.
final class BenchRunner: ObservableObject {
    /// Busy loop on the benchmark thread before the first benchmark; see `pq_bench_warm_up`.
    static let warmUpSeconds = 2.0

    @Published private(set) var status =
        "Plug in, turn off Low Power Mode and close other apps, then tap Run."
    @Published private(set) var output = ""
    @Published private(set) var summary = ""
    @Published private(set) var running = false

    private var raw = Data()
    private var pipe: Pipe?
    private var savedStdout: Int32 = -1
    private var outputFile: FileHandle?
    private var runDirectory: URL?
    private var meta: [(String, String)] = []
    private var thermalSamples: [ProcessInfo.ThermalState] = []
    /// Number of thermal samples taken when issuance_revocation returned.
    private var issuanceSampleCount: Int?
    private var thermalTimer: Timer?

    func start() {
        guard !running else { return }
        running = true
        raw = Data()
        output = ""
        summary = ""
        issuanceSampleCount = nil
        UIApplication.shared.isIdleTimerDisabled = true
        UIDevice.current.isBatteryMonitoringEnabled = true
        countdown(5)
    }

    private func countdown(_ seconds: Int) {
        if seconds == 0 {
            begin()
            return
        }
        status = "Starting in \(seconds) s. Put the phone down and do not touch it."
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.countdown(seconds - 1) }
    }

    private func begin() {
        let start = Date()
        let dir = Self.documents.appendingPathComponent("run-\(Self.stamp(start))", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let outURL = dir.appendingPathComponent("output.txt")
        FileManager.default.createFile(atPath: outURL.path, contents: nil)
        outputFile = try? FileHandle(forWritingTo: outURL)
        runDirectory = dir

        meta = [
            ("device", Self.machine()),
            ("ios", UIDevice.current.systemVersion),
            ("start", Self.iso(start)),
            ("low power at start", Self.lowPower()),
            ("battery at start", Self.battery()),
        ]

        // Thermal state about once a second while the benchmarks run.
        thermalSamples = [ProcessInfo.processInfo.thermalState]
        thermalTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            self?.thermalSamples.append(ProcessInfo.processInfo.thermalState)
        }

        // Point stdout into a pipe. The reader sees end of file once both ends are closed.
        let pipe = Pipe()
        self.pipe = pipe
        savedStdout = dup(STDOUT_FILENO)
        dup2(pipe.fileHandleForWriting.fileDescriptor, STDOUT_FILENO)
        pipe.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            if data.isEmpty {
                handle.readabilityHandler = nil
            }
            DispatchQueue.main.async { self?.received(data) }
        }

        status = "Running issuance_revocation, then showing. Do not touch the phone."
        let restore = savedStdout
        // One thread at the highest QoS, so iOS prefers a performance core; iOS cannot pin a
        // thread to a core. A large stack, as on the main thread of a desktop process.
        let thread = Thread { [weak self] in
            let qos = DispatchQoS.QoSClass(rawValue: qos_class_self()).map { "\($0)" } ?? "unknown"
            DispatchQueue.main.async {
                self?.meta.append(("thread qos", qos))
                self?.meta.append(("warm-up", "\(Self.warmUpSeconds) s busy loop, then the benchmarks"))
            }
            pq_bench_warm_up(Self.warmUpSeconds)
            pq_bench_issuance_revocation()
            DispatchQueue.main.async { self?.issuanceDone() }
            pq_bench_showing()
            dup2(restore, STDOUT_FILENO)
            try? pipe.fileHandleForWriting.close()
        }
        thread.qualityOfService = .userInteractive
        thread.stackSize = 64 << 20
        thread.start()
    }

    /// Marks the end of issuance_revocation, so the thermal samples can be split per benchmark.
    private func issuanceDone() {
        issuanceSampleCount = thermalSamples.count
        meta.append(("issuance end", Self.iso(Date())))
    }

    private func received(_ data: Data) {
        if data.isEmpty {
            finish()
            return
        }
        raw.append(data)
        output = String(decoding: raw, as: UTF8.self)
        try? outputFile?.write(contentsOf: data)
        data.withUnsafeBytes { _ = write(savedStdout, $0.baseAddress, $0.count) }
    }

    private func finish() {
        thermalTimer?.invalidate()
        thermalTimer = nil
        thermalSamples.append(ProcessInfo.processInfo.thermalState)
        try? outputFile?.close()
        outputFile = nil
        close(savedStdout)
        savedStdout = -1
        pipe = nil

        let split = min(issuanceSampleCount ?? thermalSamples.count, thermalSamples.count)
        meta += [
            ("end", Self.iso(Date())),
            ("low power at end", Self.lowPower()),
            ("battery at end", Self.battery()),
            ("thermal issuance", Self.thermalSummary(Array(thermalSamples[..<split]))),
            ("thermal showing", Self.thermalSummary(Array(thermalSamples[split...]))),
            ("thermal", Self.thermalSummary(thermalSamples)),
        ]
        summary = meta
            .map { $0.0.padding(toLength: 20, withPad: " ", startingAt: 0) + $0.1 }
            .joined(separator: "\n")
        if let dir = runDirectory {
            try? (summary + "\n").write(
                to: dir.appendingPathComponent("meta.txt"), atomically: true, encoding: .utf8)
        }

        UIApplication.shared.isIdleTimerDisabled = false
        running = false
        status = "Done. Saved to Documents/\(runDirectory?.lastPathComponent ?? "")."
    }

    // MARK: - Run conditions

    private static var documents: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    }

    /// Hardware model, such as "iPhone17,2".
    private static func machine() -> String {
        var info = utsname()
        uname(&info)
        return withUnsafeBytes(of: &info.machine) { bytes in
            String(decoding: bytes.prefix { $0 != 0 }, as: UTF8.self)
        }
    }

    private static func lowPower() -> String {
        ProcessInfo.processInfo.isLowPowerModeEnabled ? "on" : "off"
    }

    private static func battery() -> String {
        let device = UIDevice.current
        let state: String
        switch device.batteryState {
        case .charging: state = "charging"
        case .full: state = "full"
        case .unplugged: state = "unplugged"
        default: state = "unknown"
        }
        guard device.batteryLevel >= 0 else { return state }
        return "\(state), \(Int((device.batteryLevel * 100).rounded())) %"
    }

    private static func thermalSummary(_ samples: [ProcessInfo.ThermalState]) -> String {
        let names: [(ProcessInfo.ThermalState, String)] = [
            (.nominal, "nominal"), (.fair, "fair"), (.serious, "serious"), (.critical, "critical"),
        ]
        let counts = names.map { state, name in
            "\(name) \(samples.filter { $0 == state }.count)"
        }
        return counts.joined(separator: ", ") + " (\(samples.count) samples, about 1 per second)"
    }

    private static func iso(_ date: Date) -> String {
        ISO8601DateFormatter().string(from: date)
    }

    private static func stamp(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "yyyyMMdd'T'HHmmss'Z'"
        return formatter.string(from: date)
    }
}
