cask "ceibo-cap" do
  version "0.9.14"
  sha256 "b2124ef3e4527aae995d647ec8b457f9452c6618f078b8b3a18ee3dffa20c081"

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
