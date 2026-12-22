module "repo" {
  source = "git::https://github.com/chaotic-ground/terraform-github-chaotic-repository?ref=v1.0.1"

  name        = "abway"
  description = ""
  required_checks = [
    "actionlint",
    "no-long-comments",
    "repository-only",
    "rumdl",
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
