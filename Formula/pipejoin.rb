class Pipejoin < Formula
  desc "Fuse Unix pipelines into one zero-copy Rust process"
  homepage "https://github.com/cyrusradfar/pipejoin"
  # MIT + NO CLAUDE (LicenseRef-MITNC-1.0). Homebrew's SPDX list does not
  # include the custom LicenseRef identifier.
  license :cannot_represent

  on_macos do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.2/pipejoin-0.1.2-aarch64-apple-darwin.tar.gz"
      sha256 "a1e03f20ed05e0dbb61b71e099179a96be5659453d2736ed47793597e4bc1343"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.2/pipejoin-0.1.2-x86_64-apple-darwin.tar.gz"
      sha256 "bf806649c459d738fb8083150d5f1706b0fb318beb770b204682d6c7126ce4b5"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.2/pipejoin-0.1.2-aarch64-unknown-linux-musl.tar.gz"
      sha256 "8024754548448ffbd952261a63abdae0b4cffbc8afe990aa4797eda346e5bb2c"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.2/pipejoin-0.1.2-x86_64-unknown-linux-musl.tar.gz"
      sha256 "e8c5edb25c743db4af755546251076c1477e6217881b581ee0cce83b20f65c14"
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
