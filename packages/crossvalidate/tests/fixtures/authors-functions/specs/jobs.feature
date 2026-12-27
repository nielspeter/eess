Feature: Jobs

  Scenario: Retry
    Given a job that failed
    Then it is tried again
