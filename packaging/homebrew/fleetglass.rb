cask "fleetglass" do
  arch arm: "aarch64", intel: "x64"

  version "0.5.0"
  sha256 arm:   "aaf65596f9c0b014ce76ffd8881cbb3bac804f45192d2642ad2b73c9e65cf712",
         intel: "b5338e14beea37593a50608b50a2b06d7f85d2995beab45664517bdef15a2703"

  url "https://github.com/TuxoJlumoH/fleetglass/releases/download/v#{version}/Fleetglass_#{version}_#{arch}.dmg"
  name "Fleetglass"
  desc "Fast, keyboard-first, multi-cluster Kubernetes desktop client"
  homepage "https://github.com/TuxoJlumoH/fleetglass"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :catalina"

  app "Fleetglass.app"

  caveats <<~EOS
    Fleetglass is not notarized by Apple. If macOS prevents opening it,
    right-click the app in Finder and choose Open, or run:
      xattr -d com.apple.quarantine /Applications/Fleetglass.app
  EOS

  zap trash: [
    "~/Library/Application Support/dev.fleetglass.Fleetglass",
    "~/Library/Caches/dev.fleetglass.Fleetglass",
    "~/Library/Preferences/dev.fleetglass.Fleetglass.plist",
    "~/Library/Saved Application State/dev.fleetglass.Fleetglass.savedState",
  ]
end
