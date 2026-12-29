class Pipejoin < Formula
  desc "Fuse Unix pipelines into one zero-copy Rust process"
  homepage "https://github.com/cyrusradfar/pipejoin"
  # MIT + NO CLAUDE (LicenseRef-MITNC-1.0). Homebrew's SPDX list does not
  # include the custom LicenseRef identifier.
  license :cannot_represent

  on_macos do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.1/pipejoin-0.1.1-aarch64-apple-darwin.tar.gz"
      sha256 "619c4c701202ab97c7a3093d40300794315117cc22caeb6b70603e34731a8d32"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.1/pipejoin-0.1.1-x86_64-apple-darwin.tar.gz"
      sha256 "e8ef4d02c2171ddf6f0ed61b6ba29fcab29bfbfe7b8fa9a7d241a465b9d99c5b"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.1/pipejoin-0.1.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "8a9faa4b0b4989202be71bff2d37d790cfc531fe0e0a23419045de17d703bdf6"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.1/pipejoin-0.1.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "79a5ccbdabec913446750328e5bca281cdb5ff75bcbee333d190d0a4f3bac278"
    end
  end

  def install
    bin.install "pj"
    bin.install_symlink "pj" => "pj-sh"
    bin.install_symlink "pj" => "pj-bash"
  end

  test do
    assert_match "pj #{version}", shell_output("#{bin}/pj --version")
    assert_equal "cat\nwc", shell_output("#{bin}/pj shell-eligible -- 'cat a | wc -l'").chomp
    (testpath/"in.txt").write("b\na\nb\n")
    assert_equal "a\nb\n", shell_output("LC_ALL=C #{bin}/pj-sh -c 'cat #{testpath}/in.txt | sort -u'")
    assert_equal "a\nb\n", shell_output("LC_ALL=C #{bin}/pj-bash -c 'cat #{testpath}/in.txt | sort -u'")
    assert_match "BASH_VERSINFO", shell_output("#{bin}/pj init bash")
    assert_match "_pj_zsh_accept_line", shell_output("#{bin}/pj init zsh")
    assert_match "_pj_single_quote", shell_output("#{bin}/pj init fish")
  end
end
