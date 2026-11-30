cask "ceibo-cap" do
  version "0.5.0"
  sha256 "4d2ad508598510a695d206d44d5d512e5f5d6c234ebab64b23c6d825dfcdf74c"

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
  postflight do
    system_command "/usr/bin/xattr",
                   args:         ["-dr", "com.apple.quarantine", "#{appdir}/Ceibo Cap.app"],
                   must_succeed: false
  end

  zap trash: [
    "~/Library/Caches/dev.fcireza.ceibo",
    "~/Library/Preferences/dev.fcireza.ceibo.plist",
  ]
end
