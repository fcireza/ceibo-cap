import Foundation

let lowDiskThresholdBytes: Int64 = 10_000_000_000

/// Warn once per recording when free space drops below the threshold.
func shouldWarnLowDisk(freeBytes: Int64, thresholdBytes: Int64, alreadyWarned: Bool) -> Bool {
    !alreadyWarned && freeBytes < thresholdBytes
}

/// Warn once per recording when the file reaches the chosen size (decimal GB, like Finder).
func shouldWarnBigFile(bytes: Int64, limitGB: Int, alreadyWarned: Bool) -> Bool {
    !alreadyWarned && bytes >= Int64(limitGB) * 1_000_000_000
}

enum NoticeCategory {
    static let missingPermission = "missingPermission"
    static let openSettingsAction = "openSettings"
    static let screenCaptureSettingsURL = "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
}
