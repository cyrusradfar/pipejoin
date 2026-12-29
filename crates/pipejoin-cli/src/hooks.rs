//! Embedded interactive shell hooks printed by `pj init`.

/// Single-quote escape a raw pipeline string so shell evaluation preserves it
/// as exactly one argument (single quotes, newlines, empty, and Unicode safe).
#[must_use]
pub fn shell_single_quote(line: &str) -> String {
    format!("'{}'", line.replace('\'', "'\\''"))
}

const ZSH_HOOK: &str = r#"if [[ -o interactive ]]; then
  _pj_single_quote() {
    local s=$1
    s=${s//\'/\'\\\'\'}
    print -rn -- "'$s'"
  }
  _pj_zsh_accept_line() {
    local line=$BUFFER
    if [[ -z ${line//[[:space:]]/} ]]; then
      zle .accept-line
      return
    fi
    if [[ -n ${PJ_DISABLE:-} && ${PJ_DISABLE} != "0" ]]; then
      zle .accept-line
      return
    fi
    if [[ -o pipefail || -o errexit || -o errreturn ]]; then
      zle .accept-line
      return
    fi
    if ! whence -w -- pj >/dev/null 2>&1; then
      zle .accept-line
      return
    fi
    local output
    output=$(pj shell-eligible -- "$line" 2>/dev/null)
    local probe_status=$?
    if (( probe_status != 0 )); then
      zle .accept-line
      return
    fi
    local -a stage_commands
    stage_commands=("${(@f)output}")
    local command
    for command in "${stage_commands[@]}"; do
      if [[ $(whence -w -- "$command") != "$command: command" ]]; then
        zle .accept-line
        return
      fi
    done
    local quoted
    quoted=$(_pj_single_quote "$line")
    _pj_pending_line=$line
    _pj_pending_synthetic="pj -- $quoted"
    BUFFER=$_pj_pending_synthetic
    zle .accept-line
  }
  if (( ! $+functions[zshaddhistory] )) || [[ $functions[zshaddhistory] != *'_pj_pending_synthetic'* ]]; then
    if (( $+functions[zshaddhistory] )); then
      functions[_pj_prev_zshaddhistory]=$functions[zshaddhistory]
    fi
    zshaddhistory() {
      if [[ -n ${_pj_pending_synthetic:-} && $1 == "${_pj_pending_synthetic}"$'\n' ]]; then
        local original=$_pj_pending_line
        unset _pj_pending_line _pj_pending_synthetic
        print -sr -- "$original"
        return 1
      fi
      unset _pj_pending_line _pj_pending_synthetic
      if (( $+functions[_pj_prev_zshaddhistory] )); then
        _pj_prev_zshaddhistory "$@"
        return $?
      fi
      return 0
    }
  fi
  zle -N _pj_zsh_accept_line
  bindkey '^M' _pj_zsh_accept_line
fi
"#;

const BASH_HOOK: &str = r#"if [[ $- == *i* ]]; then
  if [[ ${BASH_VERSINFO[0]:-0} -lt 4 ]]; then
    printf 'pj: interactive bash hook requires bash >= 4.0; skipping\n' >&2
  else
    _pj_single_quote() {
      local s=$1
      s=${s//\'/\'\\\'\'}
      printf "'%s'" "$s"
    }
    _pj_accept_line() {
      local line=$READLINE_LINE
      if [[ -z ${line//[[:space:]]/} ]]; then
        return 0
      fi
      if [[ -n ${PJ_DISABLE:-} && ${PJ_DISABLE} != "0" ]]; then
        return 0
      fi
      if [[ -o pipefail || -o errexit ]]; then
        return 0
      fi
      if ! type -t pj >/dev/null 2>&1; then
        return 0
      fi
      local output
      output=$(pj shell-eligible -- "$line" 2>/dev/null)
      local probe_status=$?
      if (( probe_status != 0 )); then
        return 0
      fi
      local command
      while IFS= read -r command; do
        if [[ -z $command ]]; then
          continue
        fi
        if [[ $(type -t -- "$command" 2>/dev/null) != "file" ]]; then
          return 0
        fi
      done <<< "$output"
      local quoted synthetic
      quoted=$(_pj_single_quote "$line")
      synthetic="pj -- $quoted"
      history -s -- "$line"
      _pj_pending_fix=1
      _pj_expected_line=$synthetic
      READLINE_LINE=$synthetic
      READLINE_POINT=${#READLINE_LINE}
      return 0
    }
    _pj_prompt_fix() {
      if [[ -n ${_pj_pending_fix:-} ]]; then
        local expected=$_pj_expected_line
        unset _pj_pending_fix _pj_expected_line
        local last trimmed number
        last=$(builtin history 1)
        trimmed=${last#"${last%%[![:space:]]*}"}
        number=${trimmed%%[!0-9]*}
        if [[ -n $number && $last == *"  $expected" ]]; then
          builtin history -d "$number"
        fi
      fi
    }
    bind -x '"\C-x\C-p": _pj_accept_line'
    bind '"\C-m": "\C-x\C-p\C-j"'
    case "$(declare -p PROMPT_COMMAND 2>/dev/null)" in
      "declare -a"*)
        if [[ ${PROMPT_COMMAND[0]:-} != _pj_prompt_fix ]]; then
          PROMPT_COMMAND=(_pj_prompt_fix "${PROMPT_COMMAND[@]}")
        fi
        ;;
      *)
        if [[ ";${PROMPT_COMMAND:-};" != *";_pj_prompt_fix;"* ]]; then
          PROMPT_COMMAND="_pj_prompt_fix${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
        fi
        ;;
    esac
  fi
fi
"#;

const FISH_HOOK: &str = r#"if status is-interactive
    function _pj_single_quote
        set -l s $argv[1]
        set -l s (string replace -a -- '\\' '\\\\' "$s" | string collect)
        set -l s (string replace -a -- "'" "\\'" "$s" | string collect)
        printf "'%s'" "$s"
    end
    functions -e _pj_accept_line 2>/dev/null
    function _pj_accept_line
        set -l line (commandline)
        if test -z (string trim -- "$line")
            commandline -f execute
            return
        end
        if set -q PJ_DISABLE; and test -n "$PJ_DISABLE"; and test "$PJ_DISABLE" != 0
            commandline -f execute
            return
        end
        if not type -q pj
            commandline -f execute
            return
        end
        set -l probe (pj shell-eligible -- "$line" 2>/dev/null)
        set -l probe_status $status
        if test $probe_status -ne 0
            commandline -f execute
            return
        end
        for command in $probe
            if test (type -t -- "$command" 2>/dev/null) != file
                commandline -f execute
                return
            end
        end
        set -l quoted (_pj_single_quote "$line" | string collect)
        set -g _pj_original_line "$line"
        set -g _pj_synthetic_line "pj -- $quoted"
        commandline -r -- "$_pj_synthetic_line"
        commandline -f execute
    end
    functions -e _pj_postexec 2>/dev/null
    function _pj_postexec --on-event fish_postexec
        if string match -qr '^[0-3]\.' -- "$FISH_VERSION"
            builtin history merge 2>/dev/null
        end
        if set -q _pj_synthetic_line
            set -l synthetic $_pj_synthetic_line
            set -l original $_pj_original_line
            set -e _pj_synthetic_line
            set -e _pj_original_line
            history delete --exact --case-sensitive -- "$synthetic"
            if string match -qr '^[0-3]\.' -- "$FISH_VERSION"
                set -l escaped (string replace -a -- '\\' '\\\\' "$original" | string collect)
                set -l history_name fish
                if set -q fish_history; and test -n "$fish_history"
                    set history_name $fish_history
                end
                set -l history_file "$__fish_user_data_dir/$history_name"_history
                echo "- cmd: $escaped" >> "$history_file"
                echo "  when: "(date +%s) >> "$history_file"
            else
                history append -- "$original"
            end
        end
    end
    bind \r _pj_accept_line
end
"#;

/// Embedded hook script for a supported interactive shell.
#[must_use]
pub fn hook_script(shell: &str) -> Option<&'static str> {
    match shell {
        "zsh" => Some(ZSH_HOOK),
        "bash" => Some(BASH_HOOK),
        "fish" => Some(FISH_HOOK),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{hook_script, shell_single_quote};

    #[test]
    fn single_quote_helper_handles_specials() {
        assert_eq!(shell_single_quote(""), "''");
        assert_eq!(shell_single_quote("cat a | grep b"), "'cat a | grep b'");
        assert_eq!(shell_single_quote("grep 'x'"), "'grep '\\''x'\\'''");
        assert_eq!(shell_single_quote("echo 'a b'"), "'echo '\\''a b'\\'''");
        assert_eq!(
            shell_single_quote("awk '{print $1}' | cat"),
            "'awk '\\''{print $1}'\\'' | cat'"
        );
        assert_eq!(shell_single_quote("line1\nline2"), "'line1\nline2'");
        assert_eq!(shell_single_quote("héllo ✓"), "'héllo ✓'");
        assert_eq!(shell_single_quote("$HOME `x` \\"), "'$HOME `x` \\'");
    }

    #[test]
    fn hook_scripts_exist_for_supported_shells_only() {
        for shell in ["zsh", "bash", "fish"] {
            let script = hook_script(shell).unwrap_or_else(|| panic!("missing {shell}"));
            assert!(script.contains("_pj_single_quote"), "{shell}");
        }
        assert_eq!(hook_script("sh"), None);
        assert_eq!(hook_script(""), None);
        assert_eq!(hook_script("ZSH"), None);
    }
}
