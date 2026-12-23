# Raiden's isolated Nushell session. Customize the prompt here.
$env.config.show_banner = false
$env.config.edit_mode = 'emacs'
$env.config.history.file_format = 'sqlite'
$env.config.history.isolation = true
$env.config.completions.algorithm = 'fuzzy'
$env.PROMPT_COMMAND = {||
    let color = if $env.LAST_EXIT_CODE == 0 { ansi magenta_bold } else { ansi red_bold }
    let place = if $env.PWD == $nu.home-dir { '~' } else { $env.PWD | path basename }
    $"($color)($place)(ansi reset) "
}
$env.PROMPT_COMMAND_RIGHT = {|| "" }
$env.PROMPT_INDICATOR = "› "

# Show help and completions for desktop commands from the terminal.
def "rd cronos" [...args: string] { ^$env.RAIDEN_EXE cronos ...$args }
def "rd settings" [] { ^$env.RAIDEN_EXE settings }
def "rd uninstall" [] { ^$env.RAIDEN_EXE uninstall }
def "rd files" [] { ^$env.RAIDEN_EXE files }
def "rd apps" [] { ^$env.RAIDEN_EXE apps }
def "rd panel" [] { ^$env.RAIDEN_EXE panel }
def "rd reload" [] { ^$env.RAIDEN_EXE reload }
def "rd check" [] { ^$env.RAIDEN_EXE check }
def --env "rd config" [] { cd $env.RAIDEN_CONFIG_DIR }
def "rd doctor" [] { ^$env.RAIDEN_EXE doctor }

def "rd network" [action?: string] { ^$env.RAIDEN_EXE network ...([$action] | compact) }
def "rd bluetooth" [action?: string] { ^$env.RAIDEN_EXE bluetooth ...([$action] | compact) }

# Run TheFuck only on demand. The suggestion stays editable until Enter.
def "rd suggest" [line: string] {
    let helper = ($nu.config-path | path dirname | path join 'correct.py')
    if not ($helper | path exists) { return null }
    let result = (try { $line | ^/usr/bin/python3 -IB $helper | complete } catch { return null })
    if $result.exit_code != 0 { return null }
    $result.stdout
}

def fuck [] {
    let entries = (history --long | last 2)
    if (($entries | length) < 2) or ($entries.0.session_id != (history session)) or (($entries.1.command | str trim) not-in ["fuck" "rd fix"]) {
        print "No previous command in this session."
        return
    }
    let suggestion = (rd suggest $entries.0.command)
    if $suggestion == null { print "TheFuck unavailable. Check thefuck and the profile helper." } else if ($suggestion | is-empty) {
        print "No safe correction found."
    } else {
        commandline edit --replace $suggestion
    }
}

alias "rd fix" = fuck

$env.config.hooks.command_not_found = {|name|
    let suggestion = (rd suggest $name)
    if not ($suggestion | is-empty) { $"Try ($suggestion). Type 'fuck' to edit the previous command." }
}
