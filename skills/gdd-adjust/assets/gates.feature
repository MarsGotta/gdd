@zone:<zone>
Feature: <Zone> rules

  # Repeat for each rule, always with both scenarios. For a proposed red zone rule, tag both
  # with the reviewer gate id, and add a machine gate's tag to each one a test or a scan
  # could observe, even before that test is written.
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
