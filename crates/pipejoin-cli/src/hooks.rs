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
  _pj_skip_fusion() {
    local command=$1 kind=$2
    print -u2 -r -- "pj: skipped fusion: $command is $kind; run \`type $command\`"
  }
  _pj_alias_value_ok() {
    local command=$1 value=$2 is_final=$3
    local prefix="$command "
    if [[ $value != "$prefix"* ]]; then
      return 1
    fi
    local rest=${value#"$prefix"}
    if [[ -z $rest || $rest == ' '* || $rest == *' ' || $rest == *'  '* || $rest == *[[:cntrl:]]* ]]; then
      return 1
    fi
    local -a words
    words=("${(@s: :)rest}")
    if (( ${#words} == 0 )); then
      return 1
    fi
    local word
    local any_auto=0
    for word in "${words[@]}"; do
      case $word in
        --color=auto|--colour=auto)
          any_auto=1
          ;;
        --color=never|--colour=never)
          ;;
        *)
          return 1
          ;;
      esac
    done
    if (( is_final && any_auto )); then
      return 1
    fi
    return 0
  }
  _pj_classify_command() {
    local command=$1 is_final=$2
    local -a defs
    # whence -a lists every definition type; aliases[...] gives the alias value.
    defs=("${(@f)$(whence -w -a -- "$command" 2>/dev/null)}")
    local has_alias=0 has_function=0 has_builtin=0 has_reserved=0 has_file=0
    local alias_value=""
    if (( $+aliases[$command] )); then
      has_alias=1
      alias_value=${aliases[$command]}
    fi
    local def kind
    for def in "${defs[@]}"; do
      if [[ $def != "$command: "* ]]; then
        continue
      fi
      kind=${def#"$command: "}
      case $kind in
        alias) has_alias=1 ;;
        function) has_function=1 ;;
        builtin) has_builtin=1 ;;
        reserved|keyword) has_reserved=1 ;;
        command|hashed) has_file=1 ;;
        *) ;;
      esac
    done
    if (( has_alias )); then
      if ! _pj_alias_value_ok "$command" "$alias_value" "$is_final"; then
        _pj_skip_fusion "$command" "an alias"
        return 1
      fi
    fi
    if (( has_function )); then
      _pj_skip_fusion "$command" "a function"
      return 1
    fi
    if (( has_builtin )); then
      _pj_skip_fusion "$command" "a builtin"
      return 1
    fi
    if (( has_reserved )); then
      _pj_skip_fusion "$command" "a shell keyword"
      return 1
    fi
    if (( ! has_file )); then
      _pj_skip_fusion "$command" "missing"
      return 1
    fi
    return 0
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
    local count=${#stage_commands[@]}
    local index=0
    local command
    for command in "${stage_commands[@]}"; do
      index=$((index + 1))
      local is_final=0
      if (( index == count )); then
        is_final=1
      fi
      if ! _pj_classify_command "$command" "$is_final"; then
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
    _pj_skip_fusion() {
      local command=$1 kind=$2
      printf 'pj: skipped fusion: %s is %s; run `type %s`\n' "$command" "$kind" "$command" >&2
    }
    _pj_alias_value_ok() {
      local command=$1 value=$2 is_final=$3
      local prefix="$command "
      if [[ $value != "$prefix"* ]]; then
        return 1
      fi
      local rest=${value#"$prefix"}
      if [[ -z $rest || $rest == ' '* || $rest == *' ' || $rest == *'  '* || $rest == *[[:cntrl:]]* ]]; then
        return 1
      fi
      local -a words
      read -r -a words <<< "$rest"
      if (( ${#words[@]} == 0 )); then
        return 1
      fi
      local word
      local any_auto=0
      for word in "${words[@]}"; do
        case $word in
          --color=auto|--colour=auto)
            any_auto=1
            ;;
          --color=never|--colour=never)
            ;;
          *)
            return 1
            ;;
        esac
      done
      if (( is_final && any_auto )); then
        return 1
      fi
      return 0
    }
    _pj_classify_command() {
      local command=$1 is_final=$2
      local defs kind
      defs=$(type -a -t -- "$command" 2>/dev/null)
      local has_alias=0 has_function=0 has_builtin=0 has_keyword=0 has_file=0
      local alias_value=""
      if [[ -n ${BASH_ALIASES[$command]+x} ]]; then
        has_alias=1
        alias_value=${BASH_ALIASES[$command]}
      fi
      if declare -F -- "$command" >/dev/null 2>&1; then
        has_function=1
      fi
      while IFS= read -r kind; do
        case $kind in
          alias) has_alias=1 ;;
          function) has_function=1 ;;
          builtin) has_builtin=1 ;;
          keyword) has_keyword=1 ;;
          file) has_file=1 ;;
          *) ;;
        esac
      done <<< "$defs"
      if (( has_alias )); then
        if ! _pj_alias_value_ok "$command" "$alias_value" "$is_final"; then
          _pj_skip_fusion "$command" "an alias"
          return 1
        fi
      fi
      if (( has_function )); then
        _pj_skip_fusion "$command" "a function"
        return 1
      fi
      if (( has_builtin )); then
        _pj_skip_fusion "$command" "a builtin"
        return 1
      fi
      if (( has_keyword )); then
        _pj_skip_fusion "$command" "a shell keyword"
        return 1
      fi
      if (( ! has_file )); then
        _pj_skip_fusion "$command" "missing"
        return 1
      fi
      return 0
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
      local -a stage_commands
      stage_commands=()
      local command
      while IFS= read -r command; do
        if [[ -n $command ]]; then
          stage_commands+=("$command")
        fi
      done <<< "$output"
      local count=${#stage_commands[@]}
      local index=0
      for command in "${stage_commands[@]}"; do
        index=$((index + 1))
        local is_final=0
        if (( index == count )); then
          is_final=1
        fi
        if ! _pj_classify_command "$command" "$is_final"; then
          return 0
        fi
      done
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
    functions -e _pj_skip_fusion 2>/dev/null
    function _pj_skip_fusion
        printf 'pj: skipped fusion: %s is %s; run `type %s`\n' "$argv[1]" "$argv[2]" "$argv[1]" >&2
    end
    functions -e _pj_flags_ok 2>/dev/null
    function _pj_flags_ok
        set -l flags $argv[1]
        set -l is_final $argv[2]
        if test -z "$flags"
            return 1
        end
        if string match -q -- ' *' "$flags"
            return 1
        end
        if string match -q -- '* ' "$flags"
            return 1
        end
        if string match -q -- '*  *' "$flags"
            return 1
        end
        set -l words (string split ' ' -- "$flags")
        set -l any_auto 0
        for word in $words
            switch $word
                case --color=auto --colour=auto
                    set any_auto 1
                case --color=never --colour=never
                case '*'
                    return 1
            end
        end
        if test "$is_final" = 1; and test $any_auto = 1
            return 1
        end
        return 0
    end
    functions -e _pj_alias_value_ok 2>/dev/null
    function _pj_alias_value_ok
        set -l command $argv[1]
        set -l value $argv[2]
        set -l is_final $argv[3]
        set -l prefix "$command "
        if not string match -q -- "$prefix*" "$value"
            return 1
        end
        set -l plen (string length -- "$prefix")
        set -l flags (string sub --start (math $plen + 1) -- "$value" | string collect)
        _pj_flags_ok "$flags" "$is_final"
    end
    functions -e _pj_fish_alias_flags 2>/dev/null
    function _pj_fish_alias_flags
        set -l command $argv[1]
        set -l lines (functions -- "$command" 2>/dev/null)
        set -l body_lines
        for line in $lines
            set -l trimmed (string trim -- "$line")
            if test -z "$trimmed"
                continue
            end
            if string match -q -- '#*' "$trimmed"
                continue
            end
            if string match -q -- 'function *' "$trimmed"
                continue
            end
            if test "$trimmed" = end
                continue
            end
            set -a body_lines "$trimmed"
        end
        if test (count $body_lines) -ne 1
            return 1
        end
        set -l body $body_lines[1]
        set -l base "command $command"
        if not string match -q -- "$base *" "$body"
            return 1
        end
        set -l blen (string length -- "$base")
        set -l rest (string sub --start (math $blen + 2) -- "$body" | string collect)
        set -l suffix ' $argv'
        if test "$rest" = '$argv'
            printf ''
            return 0
        end
        if test "$rest" = "$suffix"
            printf ''
            return 0
        end
        if not string match -q -- "*$suffix" "$rest"
            return 1
        end
        set -l stop (math (string length -- "$rest") - (string length -- "$suffix"))
        if test $stop -lt 1
            return 1
        end
        set -l flags (string sub --start 1 --end $stop -- "$rest" | string collect)
        printf '%s' "$flags"
        return 0
    end
    functions -e _pj_classify_command 2>/dev/null
    function _pj_classify_command
        set -l command $argv[1]
        set -l is_final $argv[2]
        set -l defs (type -a -t -- "$command" 2>/dev/null)
        set -l has_function 0
        set -l has_builtin 0
        set -l has_file 0
        for kind in $defs
            switch $kind
                case function
                    set has_function 1
                case builtin
                    set has_builtin 1
                case file
                    set has_file 1
                case '*'
                    set has_builtin 1
            end
        end
        set -l has_alias 0
        if test $has_function = 1
            set -l flags (_pj_fish_alias_flags "$command" 2>/dev/null)
            set -l alias_status $status
            if test $alias_status -eq 0
                if test (count $flags) -eq 0
                    _pj_skip_fusion "$command" "an alias"
                    return 1
                end
                if not _pj_flags_ok "$flags" "$is_final"
                    _pj_skip_fusion "$command" "an alias"
                    return 1
                end
                set has_alias 1
            else
                _pj_skip_fusion "$command" "a function"
                return 1
            end
        end
        if test $has_builtin = 1
            _pj_skip_fusion "$command" "a builtin"
            return 1
        end
        if test $has_alias = 0; and test $has_file = 0
            _pj_skip_fusion "$command" "missing"
            return 1
        end
        return 0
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
        set -l stage_commands $probe
        set -l count (count $stage_commands)
        set -l index 0
        for command in $stage_commands
            set index (math $index + 1)
            set -l is_final 0
            if test $index -eq $count
                set is_final 1
            end
            if not _pj_classify_command "$command" "$is_final"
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

    fn assert_contains_all(script: &str, needles: &[&str]) {
        for needle in needles {
            assert!(script.contains(needle), "hook script missing {needle:?}");
        }
    }

    #[test]
    fn hook_scripts_use_shell_specific_safe_alias_classifiers() {
        let zsh = hook_script("zsh").unwrap_or_else(|| panic!("missing zsh"));
        assert!(!zsh.contains("type -t"), "zsh must not use type -t");
        assert_contains_all(zsh, &["whence -w", "whence -a", "aliases["]);
        let bash = hook_script("bash").unwrap_or_else(|| panic!("missing bash"));
        assert_contains_all(bash, &["BASH_ALIASES", "declare -F", "type -a -t"]);
        let fish = hook_script("fish").unwrap_or_else(|| panic!("missing fish"));
        assert_contains_all(fish, &["functions --"]);
        let common = [
            "pj: skipped fusion:",
            "--color=auto",
            "--colour=auto",
            "--color=never",
            "--colour=never",
        ];
        for script in [zsh, bash, fish] {
            assert_contains_all(script, &common);
        }
    }
}
