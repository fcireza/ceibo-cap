import AppKit
import AVFoundation
import ScreenCaptureKit

@MainActor
extension RecApp {
    /// Waits for the recording output's finish callback, giving up after 3 seconds.
    func waitForRecordingFinish() async {
        guard !recordingFinished else { return }
        await withCheckedContinuation { cont in
            finishWaiter = { [weak self] in
                self?.finishWaiter = nil
                cont.resume()
            }
            Task {
                try? await Task.sleep(for: .seconds(3))
                self.finishWaiter?()
            }
        }
    }

    /// The usable recordings folder; tells the user once per launch when the chosen one is unavailable.
    func recordingsDirectory() -> URL {
        let r = RecordingsFolder.resolve(custom: Prefs.recordingsPath, default: defaultRecordingsDirectory())
        if r.fellBack, !warnedFolderFallback {
            warnedFolderFallback = true
            post("Carpeta no disponible", body: "La carpeta elegida no está disponible; se usa ~/Movies/Grabaciones.")
        }
        return r.url
    }

    @objc func stop() {
        guard let stream, !busy else { return }
        busy = true
        Task {
            try? await stream.stopCapture()
            self.stream = nil
            self.output = nil
            self.ticker?.invalidate()
            self.monitor?.invalidate()
            self.setIcon(recording: false)
            self.busy = false
            self.recordingEnded()
        }
    }

    // MARK: Capture

    func refreshSources() async {
        guard let content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true) else { return }
        display = content.displays.first
        windows = content.windows
        let me = Bundle.main.bundleIdentifier
        var seen = Set<String>()
        apps = content.applications
            .filter { !$0.applicationName.isEmpty && $0.bundleIdentifier != me && seen.insert($0.bundleIdentifier).inserted }
            .sorted { $0.applicationName.localizedCaseInsensitiveCompare($1.applicationName) == .orderedAscending }
    }

    /// Windows of an app a user can pick: normal layer, on screen, titled. At most `maxWindowMenuItems`.
    func eligibleWindows(bundleId: String) -> [SCWindow] {
        Array(windows.filter {
            $0.windowLayer == 0 && $0.isOnScreen && $0.owningApplication?.bundleIdentifier == bundleId
                && windowMenuTitle($0.title ?? "") != nil
        }.prefix(maxWindowMenuItems))
    }

    /// Display filter that leaves the settings window out of the recording.
    func makeFilter(display: SCDisplay, app: SCRunningApplication?) -> SCContentFilter {
        let mine = windows.filter { Int($0.windowID) == settings.windowNumber }
        if let app { return SCContentFilter(display: display, including: [app], exceptingWindows: mine) }
        return SCContentFilter(display: display, excludingWindows: mine)
    }

    /// Filter for one window. A desktop-independent window filter has no display, so the settings window is not in it.
    /// Audio stays app-level: ScreenCaptureKit captures the audio of the owning app, not of the single window.
    func makeWindowFilter(window: SCWindow) -> SCContentFilter {
        SCContentFilter(desktopIndependentWindow: window)
    }

    /// Starts recording a target string (see RecordingTarget): "screen", a bundle id, or "<bundleId>::<windowID>".
    /// A window that no longer exists falls back to its app; a missing app (or a malformed target) to the screen.
    func begin(target: String) {
        guard !isRecording, !busy else { return }
        busy = true
        Task {
            defer { busy = false }
            do {
                await refreshSources()
                guard let display else { return notifyMissingPermission() }
                let parsed = RecordingTarget(target) ?? .screen
                let app = parsed.bundleId.flatMap { id in apps.first { $0.bundleIdentifier == id } }
                var window: SCWindow?
                if case .window(let id, let wid) = parsed, app != nil {
                    window = windows.first { $0.windowID == wid && $0.owningApplication?.bundleIdentifier == id && $0.isOnScreen }
                }
                let filter = window.map(makeWindowFilter) ?? makeFilter(display: display, app: app)
                // Never request the microphone from here when the permission is missing (it stays hidden in Ajustes);
                // the stored option is left as is and simply has no effect until the permission is granted.
                var micAccess = microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio))
                if mic, shouldRequestMicrophone(micAccess) {
                    _ = await AVCaptureDevice.requestAccess(for: .audio)
                    micAccess = microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio))
                }
                let captureMic = shouldCaptureMicrophone(optionOn: mic, access: micAccess)
                if shouldWarnMicrophoneMissing(optionOn: mic, access: micAccess, alreadyWarned: warnedMicrophoneMissing) {
                    warnedMicrophoneMissing = true
                    NSLog("Ceibo Cap: recording without microphone, permission missing (%@)", String(describing: micAccess))
                    post("Ceibo Cap", body: "Se grabó sin micrófono: falta el permiso. Activalo en Ajustes → Faltan permisos.")
                }
                let dir = recordingsDirectory()
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd_HH-mm-ss"
                let url = dir.appendingPathComponent("ceibo-\(f.string(from: Date())).mp4")

                let cfg = SCStreamConfiguration()
                let scale = CGFloat(filter.pointPixelScale)
                let (w, h) = outputSize(width: filter.contentRect.width * scale,
                                        height: filter.contentRect.height * scale,
                                        maxHeight: Prefs.resolution.maxHeight)
                cfg.width = w
                cfg.height = h
                cfg.minimumFrameInterval = CMTime(value: 1, timescale: CMTimeScale(Prefs.fps))
                cfg.sampleRate = Prefs.audio.sampleRate
                cfg.channelCount = Prefs.audio.channels
                cfg.showsCursor = true
                cfg.capturesAudio = systemAudio
                cfg.excludesCurrentProcessAudio = true
                cfg.captureMicrophone = captureMic

                let rc = SCRecordingOutputConfiguration()
                rc.outputURL = url
                rc.outputFileType = .mp4
                rc.videoCodecType = Prefs.codec == .hevc && rc.availableVideoCodecTypes.contains(.hevc) ? .hevc : .h264
                let out = SCRecordingOutput(configuration: rc, delegate: self)

                let s = SCStream(filter: filter, configuration: cfg, delegate: self)
                try s.addRecordingOutput(out)
                try await s.startCapture()
                let effective: RecordingTarget = app.map { a in window.map { .window(bundleId: a.bundleIdentifier, windowID: $0.windowID) } ?? .app(a.bundleIdentifier) } ?? .screen
                Prefs.lastTarget = effective.string
                stream = s; output = out; lastFile = url; recordingFinished = false; startedAt = Date()
                warnedDisk = false; warnedBig = false
                setIcon(recording: true)
                if Prefs.notifyStart { post("Grabando", body: window.flatMap { w in app.map { "Ventana: \(windowMenuTitle(w.title ?? "") ?? $0.applicationName)" } } ?? app.map { "App: \($0.applicationName)" } ?? "Pantalla completa") }
                monitor = Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.checkLimits() }
                }
                ticker = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.setIcon(recording: true) }
                }
            } catch {
                if (error as? SCStreamError)?.code == .userDeclined { return notifyMissingPermission() }
                alert("No se pudo iniciar la grabación:\n\(error.localizedDescription)\n\nRevisá Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla.")
            }
        }
    }

    nonisolated func recordingOutputDidFinishRecording(_ recordingOutput: SCRecordingOutput) {
        Task { @MainActor in 
            if let url = self.lastFile, Prefs.notifySaved { self.notifySaved(url) }
            if let url = self.lastFile,
               shouldRevealRecording(revealOnStop: Prefs.revealOnStop, saved: FileManager.default.fileExists(atPath: url.path)) {
                NSWorkspace.shared.activateFileViewerSelecting([url])
            }
            self.recordingFinished = true
            self.finishWaiter?()
        }
    }

    nonisolated func recordingOutput(_ recordingOutput: SCRecordingOutput, didFailWithError error: Error) {
        Task { @MainActor in self.alert("Falló la grabación: \(error.localizedDescription)") }
    }

    nonisolated func stream(_ stream: SCStream, didStopWithError error: Error) {
        Task { @MainActor in
            self.stream = nil; self.output = nil
            self.ticker?.invalidate(); self.monitor?.invalidate(); self.setIcon(recording: false)
            self.recordingEnded()
            self.alert("La grabación se detuvo: \(error.localizedDescription)")
        }
    }
}
