alias kept='echo top level'
alias removed='echo removed'

if [ -f ./sourced.sh ]; then
    . ./sourced.sh
fi
source "$UNKNOWN_DIRECTORY/dynamic.sh"

setup() {
    alias kept='echo function'
    alias from_function='echo function'
}

unalias removed 2>/dev/null || true
if false; then
    unalias kept
fi
alias last='echo last'
