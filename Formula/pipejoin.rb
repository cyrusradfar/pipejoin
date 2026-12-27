class Pipejoin < Formula
  desc "Fuse Unix pipelines into one zero-copy Rust process"
  homepage "https://github.com/cyrusradfar/pipejoin"
  # MIT + NO CLAUDE (LicenseRef-MITNC-1.0) or Apache-2.0. Homebrew's SPDX list
  # does not include the custom LicenseRef identifier.
  license :cannot_represent

  on_macos do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.0/pipejoin-0.1.0-aarch64-apple-darwin.tar.gz"
      sha256 "1b09fc3a51ffa17ae1fe245ca74a51523c22cf281e07c43904764401ba1623fb"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.0/pipejoin-0.1.0-x86_64-apple-darwin.tar.gz"
      sha256 "a910c591a5619160a42eff3f940c0756786c79129128703a11143054635e92d4"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.0/pipejoin-0.1.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "f9e93c9a798d0e4ffcede569581e087c152cfab731dcf0e9f711f85a73f3d9a3"
    end

    on_intel do
      url "https://github.com/cyrusradfar/pipejoin/releases/download/v0.1.0/pipejoin-0.1.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "ecd68fb8b953c8d577d0a5d8487642f84ddb45e381d0148b83f487a9dab369ca"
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
