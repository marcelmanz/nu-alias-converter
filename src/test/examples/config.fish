alias gs 'git status'
source ./.bash_aliases
if status is-interactive
    abbr -a gco git checkout
    alias clean 'git rm (git ls-files --deleted)'
end
abbr -a --position anywhere L '| less'
