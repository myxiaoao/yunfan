cask "yunfan" do
  version "2026.12.27"
  sha256 "5482ca155cb65c4f3650b52fce6ed91e75cec17fa0724fd262b376eff764ba63"

  url "https://github.com/myxiaoao/yunfan/releases/download/v#{version}/Yunfan-#{version}-arm64.zip"
  name "Yunfan"
  name "云帆"
  desc "Proxy client with rules, groups and TUN, on top of sing-box"
  homepage "https://github.com/myxiaoao/yunfan"

  auto_updates true
  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "Yunfan.app"
  binary "#{appdir}/Yunfan.app/Contents/Helpers/yunfan"

  # The app is signed ad hoc, not notarized by Apple: Gatekeeper would refuse to open it. The checksum
  # above is what vouches for the download.
  postflight_steps do
    run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{appdir}}/Yunfan.app"]
  end

  uninstall quit: "io.github.myxiaoao.yunfan"

  zap trash: [
    "~/Library/Application Support/io.github.myxiaoao.yunfan",
    "~/Library/Preferences/io.github.myxiaoao.yunfan.plist",
  ]

  caveats <<~EOS
    Yunfan is not notarized by Apple. This cask removes the quarantine mark
    from it, so that macOS opens it.

    It lives in the menu bar and has no icon in the Dock.

    Before you uninstall it, turn off "Open Yunfan at login" (登录时打开云帆)
    in its settings, and if you used TUN mode, take back the kernel's
    permission to run as root with "Revoke…" (撤销授权…) under "Settings →
    Kernel & Nodes" (设置 → 内核和节点).
  EOS
end
