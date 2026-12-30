class Statementproof < Formula
  desc "Turns bank statements into verified files for your budget program"
  homepage "https://github.com/Lavantech/StatementProof"
  license any_of: ["MIT", "Apache-2.0"]
  head "https://github.com/Lavantech/StatementProof.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/program")
  end

  test do
    system bin/"statementproof", "setup", "--skip-claude-code"
    assert_path_exists testpath/"StatementProof/statements"

    client = { name: "brew", version: "1" }
    params = { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: client }
    request = { jsonrpc: "2.0", id: 1, method: "initialize", params: params }
    answer = pipe_output("#{bin}/statementproof mcp", "#{request.to_json}\n", 0)
    assert_equal 1, JSON.parse(answer)["id"]
  end
end
