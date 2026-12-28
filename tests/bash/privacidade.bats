#!/usr/bin/env bats
# Cada caso planta um problema em um repositório novo e exige que tests/privacidade.py o aponte sem repetir o valor.

setup() {
  SCRIPT="$BATS_TEST_DIRNAME/../privacidade.py"; cd "$BATS_TEST_TMPDIR" || exit 1
  OK="1+ana@users.noreply.github.com"
  # Montado aqui: escrito inteiro, a própria conferência recusaria este arquivo
  DOMAIN="empresa"; DOMAIN+=".test"; BAD="ana.real@$DOMAIN"
  export GIT_AUTHOR_NAME=ana GIT_COMMITTER_NAME=ana GIT_AUTHOR_EMAIL="$OK" GIT_COMMITTER_EMAIL="$OK"
  git init -q . && commit "docs: começar"
}
commit() { git commit -q --allow-empty -m "$1"; }
aceita() { run python3 -B "$SCRIPT" "${@:-HEAD}"; echo "$output"; [ "$status" -eq 0 ]; }
recusa() {
  local expected="$1"; shift
  run python3 -B "$SCRIPT" "${@:-HEAD}"; echo "$output"
  [ "$status" -eq 1 ]; [[ "$output" == *"$expected"* ]]; [[ "$output" != *"$BAD"* ]]
}

@test "privacidade: só noreply, exemplos e endereço do GitHub passam" {
  echo "a@example.com git@github.com $OK" > a; git add a; commit "docs: citar exemplos"; git tag -a v1.0.0 -m "Workmode 1.0.0"; aceita
}
@test "privacidade: e-mail real de autor, committer ou tag" {
  GIT_AUTHOR_EMAIL="$BAD" commit "docs: autor"; recusa "e-mail de autor"
  git reset -q --hard HEAD~1; GIT_COMMITTER_EMAIL="$BAD" commit "docs: committer"; recusa "e-mail de committer"
  git reset -q --hard HEAD~1; GIT_COMMITTER_EMAIL="$BAD" git tag -a v1.0.0 -m "Workmode 1.0.0"; recusa "tag v1.0.0"
}
@test "privacidade: endereço que só parece noreply é recusado" {
  GIT_AUTHOR_EMAIL="${OK}.$DOMAIN" commit "docs: autor"; recusa "e-mail de autor"
}
@test "privacidade: e-mail em arquivo é achado mesmo depois de apagado" {
  echo "x $BAD" > a; git add a; commit "docs: pôr"; git rm -q a; commit "docs: tirar"; recusa "a:1"
}
@test "privacidade: crédito de ferramenta em commit ou tag" {
  commit "$(printf 'docs: x\n\nCo-Authored-By: b <b@example.com>')"; recusa "mensagem: crédito"
}
@test "privacidade: título e descrição do PR" {
  echo '{"pull_request": {"title": "docs: x", "body": null}}' > e.json; aceita HEAD --evento e.json
  echo '{"pull_request": {"title": "docs: x", "body": "Generated with x"}}' > e.json; recusa "descrição do PR" HEAD --evento e.json
  echo "{\"pull_request\": {\"title\": \"de $BAD\", \"body\": \"\"}}" > e.json; recusa "título do PR" HEAD --evento e.json
  echo '{"ref": "refs/heads/main"}' > e.json; aceita HEAD --evento e.json
}
@test "privacidade: lista particular de termos" {
  echo "Feito por Ana Real" > a; git add a; commit "docs: citar"; aceita
  printf 'ana real\n\n' > "$BATS_TEST_TMPDIR/termos"; recusa "a:1" HEAD --termos termos
}
@test "privacidade: intervalo confere só o que é novo, e vazio é erro" {
  GIT_AUTHOR_EMAIL="$BAD" commit "docs: antigo"; commit "docs: novo"; aceita HEAD~1..HEAD
  run python3 -B "$SCRIPT" HEAD..HEAD; [ "$status" -eq 1 ]
}
