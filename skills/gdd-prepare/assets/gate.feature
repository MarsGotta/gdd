@gate:<gate>
Feature: <Gate>
  <What this gate judges, in one sentence.>

  Rule: When it runs

    Scenario: <what triggers this machine gate>
      Given <a change that touches "<pathspec>", a scheduled pass or a deployment>
      Then the "<gate id>" gate applies

  Rule: It closes

    @check:<gate id>
    Scenario: <the example the gate must reject>
      Given <a change that does the wrong thing>
      When the gate runs
      Then the gate fails and names what is wrong
