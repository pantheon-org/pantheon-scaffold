Feature: skill
  `pantheon-scaffold skill` carries the migrate-repository skill, which walks an agent through `migrate`. A migration starts in a
  repository that has no scaffold files, so the runner holds the skill itself: it prints it, lists it, writes it to a folder, or
  installs it into the skills folder of an agent, through the agent detection of the shared dev kit.

  Scenario: with no option it prints the skill
    When I run "skill"
    Then the exit code is 0
    And the output contains "name: migrate-repository"
    And the output contains "## Procedure"

  Scenario: --list names the files of the skill
    When I run "skill --list"
    Then the exit code is 0
    And the output contains "SKILL.md"
    And the output contains "references/classify-drift.md"

  Scenario: --file prints one reference
    When I run "skill --file references/classify-drift.md"
    Then the exit code is 0
    And the output contains "# Sorting a drifted file"

  Scenario: --file with a name the skill does not have is a usage error
    When I run "skill --file nope.md"
    Then the exit code is 2
    And the error contains "no file nope.md"

  Scenario: --write puts the skill in a folder
    Given a new empty repository
    When I run "skill --write <repo>/out"
    Then the exit code is 0
    And the file "out/migrate-repository/SKILL.md" exists
    And the file "out/migrate-repository/references/classify-drift.md" exists

  Scenario: --install names the folder it would write and writes nothing on a dry run
    Given a new empty repository
    When I run "skill --install --agent claude-code --dry-run"
    Then the exit code is 0
    And the output contains "claude-code: would install to"

  Scenario: --install with an agent the dev kit does not know is a usage error
    When I run "skill --install --agent nope"
    Then the exit code is 2
    And the error contains "no agent nope"
