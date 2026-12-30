cask "ceibo-cap" do
  version "0.9.28"
  sha256 "a4c9a2deda9dd7317f1b93e32aea02ce4e336398d45ff2e4e33ae85e6eb0dc1a"

  url "https://github.com/fcireza/ceibo-cap/releases/download/v#{version}/CeiboCap-#{version}.dmg"
  name "Ceibo Cap"
  desc "One-click screen recorder for the menu bar"
  homepage "https://github.com/fcireza/ceibo-cap"

  livecheck do
    url :url
    strategy :github_latest
  end

  # The app updates itself with Sparkle (signed appcast on each release).
  auto_updates true
  depends_on macos: :sequoia

  app "Ceibo Cap.app"

  # The app is signed ad hoc, not notarized: without this macOS asks to confirm the first launch.
  postflight_steps do
    run "/usr/bin/xattr",
        args:         ["-dr", "com.apple.quarantine", "{{appdir}}/Ceibo Cap.app"],
        must_succeed: false
  end

  zap trash: [
    "~/Library/Caches/dev.fcireza.ceibo",
    "~/Library/Preferences/dev.fcireza.ceibo.plist",
  ]
end
