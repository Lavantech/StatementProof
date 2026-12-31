#!/bin/sh
set -eu

release=https://github.com/Lavantech/StatementProof/releases/download/v$1
checksums=$(cat)

checksum() {
    echo "$checksums" | awk -v name="statementproof-$1.tar.gz" '
        $2 == name && length($1) == 64 { print $1; is_found = 1 }
        END { exit !is_found }
    ' || {
        echo "error: there is no checksum for $1" >&2
        exit 1
    }
}

mac_arm=$(checksum aarch64-apple-darwin)
mac_intel=$(checksum x86_64-apple-darwin)
linux_arm=$(checksum aarch64-unknown-linux-musl)
linux_intel=$(checksum x86_64-unknown-linux-musl)

cat <<EOF
class Statementproof < Formula
  desc "Turns bank statements into verified files for your budget program"
  homepage "https://github.com/Lavantech/StatementProof"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "$release/statementproof-aarch64-apple-darwin.tar.gz"
      sha256 "$mac_arm"
    end
    on_intel do
      url "$release/statementproof-x86_64-apple-darwin.tar.gz"
      sha256 "$mac_intel"
    end
  end

  on_linux do
    on_arm do
      url "$release/statementproof-aarch64-unknown-linux-musl.tar.gz"
      sha256 "$linux_arm"
    end
    on_intel do
      url "$release/statementproof-x86_64-unknown-linux-musl.tar.gz"
      sha256 "$linux_intel"
    end
  end

  def install
    bin.install "statementproof"
    doc.install Dir["licenses/*"]
  end

  test do
    system bin/"statementproof", "setup", "--skip", "claude-code"
    assert_path_exists testpath/".local/share/statementproof"
  end
end
EOF
