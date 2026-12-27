# shellcheck shell=bash
check_claude() { check_tool claude claude; }
apply_claude() {
  local v; v=$(get versions.claude.tested)
  change "instalar Claude Code $v com npm" npm_install "@anthropic-ai/claude-code@$v" claude
}
