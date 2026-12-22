module "repo" {
  source = "git::https://github.com/chaotic-ground/terraform-github-chaotic-repository?ref=v1.0.1"

  name        = "abway"
  description = "Run Amber code across Amber compiler versions: syntax lowering and standard library backports"
  required_checks = [
    "actionlint",
    "amber (0.5, 0.5.1-alpha)",
    "no-long-comments",
    "repository-only",
    "rumdl",
    "rust",
    "semantic-pull-request",
    "taplo",
    "typos",
    "yamllint",
    "zizmor",
  ]
  github_actions = var.github_actions
}

import {
  id = "abway"
  to = module.repo.github_repository.this
}
import {
  for_each = var.github_actions ? {} : { alerts = 0 }
  id       = "abway"
  to       = module.repo.github_repository_vulnerability_alerts.this[each.value]
}
