Feature: the Plumber security-jobs control
  `.plumber.yaml` turns on the container-tag and Docker-in-Docker controls for every repository: their findings are
  Medium and High, so they never block under the default gate. `options.plumberSecurityJobs` also turns on
  `securityJobsMustNotBeWeakened`, whose finding is Critical and blocks a pull request (docs/workflow-layer.md).

  Scenario: the option adds the security-jobs control beside the two default ones
    Given a new git repository
    And the project "plumber-security-jobs"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".scaffold/plumber.yaml" contains "    securityJobsMustNotBeWeakened:\n      enabled: true\n"
    And the file ".scaffold/plumber.yaml" contains "    containerImageMustNotUseForbiddenTags:\n      enabled: true\n"
    And the file ".scaffold/plumber.yaml" contains "    pipelineMustNotUseDockerInDocker:\n      enabled: true\n"

  Scenario: the option while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "plumber-security-jobs-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.plumberSecurityJobs is true but options.without leaves out "plumber"'
    And the file ".scaffold/plumber.yaml" does not exist
