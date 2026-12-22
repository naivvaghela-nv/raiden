# Raiden's isolated Nushell session. Customize the prompt here.
$env.config.show_banner = false
$env.config.edit_mode = 'emacs'
$env.config.history.file_format = 'sqlite'
$env.config.history.isolation = true
$env.config.completions.algorithm = 'fuzzy'
$env.PROMPT_COMMAND = {||
    let color = if $env.LAST_EXIT_CODE == 0 { ansi yellow_bold } else { ansi red_bold }
    let place = if $env.PWD == $nu.home-dir { '~' } else { $env.PWD | path basename }
    $"($color) (ansi reset)($place) "
}
$env.PROMPT_COMMAND_RIGHT = {|| "" }
$env.PROMPT_INDICATOR = "› "

# Show help and completions for desktop commands from the terminal.
def "rd apps" [] { ^$env.RAIDEN_EXE apps }
def "rd panel" [] { ^$env.RAIDEN_EXE panel }
def "rd reload" [] { ^$env.RAIDEN_EXE reload }
def "rd check" [] { ^$env.RAIDEN_EXE check }
def --env "rd config" [] { cd $env.RAIDEN_CONFIG_DIR }
