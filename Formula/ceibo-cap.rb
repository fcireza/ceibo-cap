class CeiboCap < Formula
  desc "One-click screen recorder for the tray (Linux, X11)"
  homepage "https://github.com/fcireza/ceibo-cap"
  url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.11/ceibo-0.9.11-linux-x86_64.tar.gz"
  sha256 "e728243c98866ff5860859983bd7711466b94b7cbf297ef4082e0136b57b8c82"
  license all_of: ["MIT", "GPL-2.0-or-later"]

  livecheck do
    url :stable
    strategy :github_latest
  end

  depends_on arch: :x86_64
  depends_on :linux

  resource "gnome-extension" do
    url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.11/ceibo-0.9.11-gnome-extension.zip"
    sha256 "d9d384ba78331c229bba86d41a3e0f8a5fac63d601d8aa84dd03889d7d6cddae"
  end

  def install
    bin.install "ceibo-app", "ceibo-gnome-extension"
    pkgshare.install "README.txt"
    ext = resource("gnome-extension")
    ext.fetch
    # The helper hands the original zip to `gnome-extensions install`; the extracted files are for reference.
    cp ext.cached_download, pkgshare/"ceibo-gnome-extension.zip"
    (pkgshare/"gnome-extension").install ext
  end

  def caveats
    <<~EOS
      Ceibo Cap needs these host libraries (install them with your distribution's package manager):
        webkit2gtk-4.1, ayatana-appindicator, ffmpeg, and x11-utils (xprop, xwininfo: window list).
      It records on X11 only: on Wayland it captures nothing and says so.

      GNOME extension: Homebrew does not touch your home directory. To install or update it, run as your user:
        ceibo-gnome-extension
      Then log out and back in (Wayland) or restart GNOME Shell with Alt+F2, r (X11).
    EOS
  end

  test do
    ENV["HOME"] = testpath
    ENV["CEIBO_SETTINGS_PATH"] = (testpath/"settings.json").to_s
    system bin/"ceibo-app", "settings"
    assert_path_exists pkgshare/"ceibo-gnome-extension.zip"
  end
end
