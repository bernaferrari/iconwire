"""Generate a Homebrew formula from the verified release artifacts."""
import hashlib
import re
import sys
from pathlib import Path

tag = sys.argv[1]
if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?", tag):
    sys.exit("Expected a version tag such as v0.1.0")
base = "https://github.com/bernaferrari/iconwire"
print(f'''class Iconwire < Formula
  desc "Import and migrate Material Symbols in Flutter and Compose"
  homepage "{base}"
  version "{tag[1:]}"
  license "MIT"
''')
for condition, name in [
    ("on_macos do\n    on_arm do", "macos-aarch64"),
    ("on_macos do\n    on_intel do", "macos-x86_64"),
    ("on_linux do\n    on_intel do", "linux-x86_64"),
]:
    file = Path(f"iconwire-{name}")
    checksum = hashlib.sha256(file.read_bytes()).hexdigest()
    print(f'''  {condition}
      url "{base}/releases/download/{tag}/{file}", using: :nounzip
      sha256 "{checksum}"
    end
  end
''')
print('''  def install
    bin.install Dir["iconwire-*"].first => "iconwire"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/iconwire --version")
  end
end''')
