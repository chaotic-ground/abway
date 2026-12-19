import {
  id = "retrossil"
  to = github_repository.this
}
resource "github_repository" "this" {
  allow_auto_merge            = true
  allow_merge_commit          = false
  allow_rebase_merge          = false
  allow_squash_merge          = true
  allow_update_branch         = true
  archived                    = false
  archive_on_destroy          = true
  auto_init                   = false
  delete_branch_on_merge      = true
  description                 = "Run newer Amber code on older Amber compilers: syntax lowering and standard library backports"
  has_discussions             = false
  has_issues                  = true
  has_projects                = false
  has_wiki                    = false
  name                        = "retrossil"
  squash_merge_commit_message = "COMMIT_MESSAGES"
  squash_merge_commit_title   = "COMMIT_OR_PR_TITLE"
  topics                      = ["amber", "amber-lang", "bash", "polyfill", "transpiler"]
  visibility                  = "public"
  web_commit_signoff_required = false

  dynamic "security_and_analysis" {
    for_each = var.github_actions ? [] : [true]
    content {
      secret_scanning {
        status = "enabled"
      }
      secret_scanning_push_protection {
        status = "enabled"
      }
    }
  }

  lifecycle {
    ignore_changes = [
      archive_on_destroy,
      ignore_vulnerability_alerts_during_read,
    ]
  }
}
