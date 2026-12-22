# github-template

The shared CI set for new chaotic-ground repositories. A copy owns its files
from the start and changes them as it likes; nothing here is pulled in later.

Use at your own risk.

## What is in it

- `lint.yml`: actionlint, rumdl, taplo, yamllint, zizmor, typos and
  [no-long-comments](https://github.com/chaotic-ground/no-long-comments)
- `semantic-pull-request.yml`: Conventional Commits pull request titles, and
  [repository-only-action](https://github.com/chaotic-ground/repository-only-action)
  for changes that touch only repository files
- `tofu.yml` and `.tf/`: repository settings through
  [terraform-github-chaotic-repository](https://github.com/chaotic-ground/terraform-github-chaotic-repository)
- `automerge.yml`: auto-merge for Dependabot patch and minor updates
- Dependabot for actions, uv and `.tf`; updatecli for the tool versions in
  `.tool-versions`

Language tooling, tests and releases are left to each repository.

## Starting a new repository

A name-only [repository request](https://github.com/chaotic-ground/chaotic-ground-rules/issues/new?template=request.yml)
creates the repository from this template and does steps 1 and 2 for you, except the description.

1. Replace `github-template` with the new repository's name everywhere.
2. Delete `.tf/ruleset-import.tf`, which imports this template's own ruleset.
   In `.tf/repository.tf`, remove `is_template` and write the description.
3. Rewrite this README.
4. Add the repository's own lint and test jobs, list them in
   `required_checks`, and add its files to the `repository-only` paths.
5. Run `tofu apply` in `.tf/` with your own token, then add an import block
   for the ruleset it created (`<name>:<ruleset id>`) in `.tf/ruleset-import.tf`.
