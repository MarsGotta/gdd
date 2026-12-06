@zone:<zone>
Feature: <Zone> rules

  # Give each rule both scenarios. Tag the reviewer gate for a protected rule.
  # Add the id of a machine gate where one checks the outcome.
  Rule: <what must never happen here, in the person's words>

    @check:<gate id>
    Scenario: <the example the gate must reject>
      Given <a change that does the wrong thing>
      When the gate runs
      Then <where the breach is visible, with the file and line when a machine gate fails>

    @check:<gate id>
    Scenario: <an example the gate must accept>
      Given <a change that does the right thing>
      When the gate runs
      Then <what shows the rule held and where>
