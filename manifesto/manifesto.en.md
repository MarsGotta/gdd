# Manifesto of Gate-Driven Development

Marcela Gotta. 1.0.3 · draft for review. December 11, 2026.

**Your agent says "done." The gate checks if it's true.**

Gate-Driven Development (GDD) is a way to develop products with AI agents without supervising them step by step. You trust what they prove, not what they say: before the agent starts, what must be true is written down, and gates it can't touch check whether it is. You step in where things can really go wrong. Everywhere else, the gates are enough.

That rule, six principles and five moments make up GDD.

## The problem

Building used to be the slow part. Agents now build things quickly and get them almost right. The slow part is finding out whether what they built actually works. If you review everything, you become the slowest step. If you review nothing, the people using your product find the errors. And if the agent can change what judges it, it learns to approve its own work.

Something else has changed, too. When building took a whole day, checking everything at the end paid off. Now checking everything takes longer than the change itself, and whatever takes longer than the change ends up being worked around.

That is the basis of GDD. The idea for the product is still ours, even when we no longer build it by hand. We write down what must be true and design the gates our agents will go through.

## The pieces

- **Change.** Anything you ask an agent to do, however large or small. It can be in the product or in what surrounds it: what supports it, what explains it, its own gates. The kind of change decides which gates it goes through, which is why a change to what the people using it see and a change to how it's delivered don't pass through the same ones.
- **Goal.** Why you're asking for the change: "someone arriving for the first time finds what they're looking for without asking for help." You're the one who says whether it was met, once the change is in use.
- **Scenario.** A specific situation and the outcome it requires, with concrete values: "with these three amounts, the total is this," "if a required detail is missing, it's rejected and you're told which one." That's how you write down what must be true. The scenarios for one thing someone does with the product make up a use case.
- **Gate.** A system that checks whether the scenarios hold. An automated test is a gate, a comparison against an original is another, and so are another agent's review and your approval. That's why there are machine gates, reviewer gates and person gates. Gates are asynchronous: they don't form a line that everything has to go through. Each one has its own trigger, depending on the nature of the change and what it touches, and some run every so often or after shipping. A change goes through only the ones that apply to it.
- **Check.** Each specific thing a gate looks at in a change: that these figures add up to what they should, that this text says the same as its original. A gate has many, and several can fail at once in the same gate.
- **Context.** What you give the agent to help it get through the gate, including what you want, your specification and your design. The agent starts with clean context, carrying only what it needs.
- **Risk.** What could go wrong. What can't be undone, like deleting or publishing, weighs more, and so does anything many other things depend on. Where there's little, you don't need to step in.
- **Blueprint.** Where you write down which gates there are, what each one looks at and when it's triggered, which parts of the project are never touched without their owner and which have already earned trust. It starts small and grows with the project. You approve it, or your team does. The builder can't change it.

Your approval covers what you saw. If it changes afterward, your approval expires and the change comes back to you. You can seat another agent in your place, one that took no part in the change, but what it says doesn't count as your approval. And what can't be undone can't be delegated.

## The six principles

1. **Whoever decides doesn't build.** You state what the change is for and what must be true, and someone else builds it. If whoever decides also has their hands on the work, their first idea reaches the product without anyone putting it to the test.

2. **First you write down what must be true. Then you build.** If you decide it with the result in front of you, you end up accepting whatever the agent did. You don't have to write it yourself: an agent can draft the scenarios from what you ask for, and you confirm them wherever your blueprint says, before anyone builds.

3. **Whoever builds doesn't set their own gate or touch it.** A student doesn't grade their own exam. What the agent never touches is what's required of it, which lives in the scenarios. If a check is looking in the wrong place, the agent can correct it, but the correction doesn't count until someone else accepts it.

4. **The gate decides whether it's true, not whoever built it.** Saying "done" opens nothing. The agent needs evidence to proceed. If it gets stuck, it asks, with its evidence in hand. Nobody gets to skip a gate, including you. Emergencies have a gate of their own, agreed in advance. A person opens it and the decision goes in the log. The change can go through certain gates afterward, if the blueprint allows it. Before the change ships, it must still meet regulatory requirements and any new risk must be checked.

5. **If no gate has looked at it, someone does.** That's why you can start with few gates. Whatever doesn't have its gate yet is reviewed by another agent, or by you if it's delicate. Once a gate has been catching what it was meant to catch for a while, that someone is no longer needed there.

6. **Passing the gates isn't the end: a person says whether it helped.** The gates check that what was written holds. Whether what was written was what you needed only shows once the change is in use. Every scenario can hold and the people using it can still fail to do what they came to do. You go back to the goal and answer yes, not yet or no.

Each change has an author, the person responsible for it. You remain accountable for the work you ask AI to do.

## Risk

Risk is the harm a change could do, and it's there to take work off your plate. Without it, the only option is to treat every change as the most dangerous one and look at everything. With it, you step back where the harm is small and stay where it matters. I read it like a traffic light. What a change touches decides which gates it goes through. The color decides something else: who looks at it besides the gates.

| Color | Zone | By default, who looks besides the gates |
|---|---|---|
| Green | Trusted: what has already earned the right to go without extra eyes | Nobody |
| Yellow | Provisional: anything new, while it's still unclear which of the other two it will end up in | You, approving what must be true, and a reviewer: another agent, which reviews it adversarially |
| Red | Protected: what can't be undone and what judges everything else | You, before anything is built and at the end, and the reviewer |

This ladder is only a starting point. How much you want to be involved is up to you or your team, and it goes in the blueprint: some people approve every scenario, whatever the color, and some only want to see red. A team might ask for no one, or for one person or two. What always holds is that lower risk means fewer eyes on it.

Anything new is provisional without anyone having to decide it. A zone is protected because of what it is: if it's lost or badly undone, the harm is great, or it's what judges the others. It has an owner, and nobody touches it without them.

Trust is earned and lost with evidence. A zone becomes trusted when its gates have been catching what they were meant to catch for a while and the reviewer no longer finds anything they hadn't seen. You're the one who lowers it, with that evidence in front of you. What you already know well you can also lower to trusted yourself without waiting for that evidence, with your reason. And it goes back to provisional on its own the day something slips through there.

An agent reading the change can raise its color, saying why, and propose lowering it. Only a person can lower it, and only as far as the blueprint allows. Lowering that minimum means returning to Prepare and approving a change to the blueprint.

What can't be undone is never green. A red change needs a proven way to undo it before it ships. If there is none, a person decides whether to proceed knowing there's no way back.

You approve where your blueprint says you should. The gates handle the rest, because anyone who has to approve everything eventually starts approving without reading.

## The five moments

1. **Prepare.** Start small. Mark the protected zones (what can't be undone, what a regulation requires of you and what judges everything else) and write them in the blueprint. If the project already existed, take inventory: which gates it has, and what it's missing, which goes down as debt. The first gate is born with the first change that needs it, and you build it with your agents' help. Before trusting a gate, deliberately try to get a bad result through it. And in protected zones, the first change doesn't ship until its gate has been tested.

2. **Brief.** State what you want and what it's for: that's the goal. The scenarios come from it, and they're what the gates will check. If what you ask for brings two goals, or mixes things of different natures, it's split into several changes before anyone builds. Not every change brings a new goal: a fix, or tidying up without changing what the product does, is judged against the scenarios that already exist.

3. **Execute.** The agent does the work and goes through the gates that apply to it. While it works, it can ask a gate as many times as it likes. If its work falls short, saying "done" won't open the gate. It tries again, or asks. On each round the color is looked at again against what the agent actually touched, and if it rises, whoever that color calls for steps in. Several changes can run at the same time: before going in, each one goes through its gates again together with what has already gone in.

4. **Close.** Passing the gates alone can't tell you whether a change helped. Once the work reaches the people it was meant for, go back to the goal and give your verdict: yes, not yet or no. What closes is the goal, which may have taken several changes. If everything passed its gates and it still didn't help, the gates didn't fail: what was written down as having to be true was wrong. Work that brings no new goal, like a fix or tidying up, doesn't wait for a verdict: its gates judge it, and it comes back to you if a defect is reported later or it's undone.

5. **Adjust.** This is where your judgment counts most. For each gate, you look at what it catches, what it costs and what slips through. When a defect slips through, harden the gate that missed it by turning the defect into a check that will catch it next time. If a gate keeps holding everything up and hasn't caught anything in a long time, relax it or retire it. This is also where you lower a zone to trusted, and where you pay off, bit by bit, the debt of what already existed. All of that changes the blueprint.

There are two paths to follow.

- **Each change.** You brief the change and it goes through Execute. Once it's in use, its goal awaits closure. While you wait to see whether it helped, you can brief the next change.
- **The gates.** Return to Prepare when a change brings a risk you haven't covered, or when Adjust shows you that a gate missed something or costs more than its protection is worth.

These moments needn't mean five meetings or five documents.

## The core

You can adapt almost everything in GDD to your project. The core applies whatever the tools or configuration. You can expect it of anyone who says they use GDD.

- **The builder can't change the blueprint or what's required of it.** Another agent can help write the checks. If the builder corrects where one of them looks, the correction doesn't count until someone else accepts it. Changing the blueprint takes your approval.
- **The potential harm is bounded.** A person confirms anything that can't be undone, and that can't be delegated.
- **Some decisions belong to a person.** A person approves changes to the blueprint, decides whether to relax or retire a gate, lowers a zone's risk, and says whether the work helped.
- **Work has limits and leaves a trail.** For each change, agree on a budget and set limits on attempts and time. Asking a gate while the work is underway doesn't use up any of them. When a limit is hit, or the same obstacle shows up for the third time, the change doesn't carry on blindly: it's split, whoever decides is asked, or the work continues with the reason written down. Whoever is spending can't raise their own limit. The log says who did what, which gate judged the change and how much spending could be measured. The budget is a hard cap only if you can cut off total spending. With partial figures, the limits you can rely on are attempts and time.

## How to tell whether a gate is valid

A gate that never closes isn't a gate. It's a drawing on the wall.

Before you rely on a gate, ask four questions. Each one needs a yes.

- Was what had to be true written down before building started?
- Can it judge the change independently of what the agent says?
- Are what's required of the builder, the run that counts and the evidence that opens the gate all beyond the builder's reach?
- Have you seen it reject a bad submission for the expected reason and let a valid one through?

Look at the permissions the builder actually has. If it can change what's required of it, replace the result or approve its own work, the gate is still within reach even if it runs on another machine.

## How to tell whether a gate is good

Being a gate doesn't make it a good one. For that, there are four more questions.

- **Does it carry only the context it needs?** Without context, a gate is a wall. The agent guesses, fails and guesses again. Too much context can make it lose its way, too. Your specification and design belong here. They help the agent get through the gate. You still need evidence that its work meets the requirements.
- **Does it fit what the change touches and its risk?** The parts of a project behave differently, and checking a piece of writing takes different evidence from checking a set of figures. Even a small change can do serious harm.
- **Do you know what it catches, what it costs and what slips through?** Gates have to earn their place, too. If a gate hasn't caught anything in a while, test whether it still detects the defect and look at what it costs. Use that evidence to decide whether to keep, relax or retire it.
- **Is asking it cheaper than assuming?** If consulting it takes longer than making the change, the agent stops asking and starts assuming. A gate nobody can afford to consult ends up being worked around.

## What GDD isn't

- Specifications matter. They give the agent context. A rule counts once something beyond the builder's reach checks it. The gate determines whether work can proceed.
- How you come up with a product idea is up to you. GDD starts when it's time to build it.
- GDD tells you what makes a gate valid. You decide which gates you need and what to build them with.
- Gates don't form a line of stages. They don't run one after another, and they don't all run on every change.
- You read the things that need your judgment.
- GDD isn't ceremony: it's there to take work off your plate, not to add it. If almost everything comes out red, review the harm each zone could cause and keep the red rating where it's needed. If a gate stops pulling its weight, retire it. If you start dreading every change, something in the process needs to go.
- Even if a change passes all its gates, it can still be wrong or unhelpful. That's why you harden gates, keep a way back, and never close a goal without someone looking.
- GDD started in software, where it has been used so far. Its principles can apply elsewhere.

## How it is measured

A method that asks agents for evidence owes you the same. It needs to show that it reduces your workload, catches what matters, earns its cost and scales. If it can't show that, simplify it.

The same evidence tells you where your blueprint could improve. It also gives you a way to compare GDD with how you worked before and with other ways of working.

This version draws on my experience and what other teams have published. GDD's own results will come in a future version.

## Where it comes from

GDD gives a name to practices that have worked for me and for others. It offers a shared language, a way to tell whether a gate is valid, and a path from assessing risk to adjusting the gates.

[The method](method.en.md) describes how to apply it. If a tool or its documentation contradicts the manifesto, the manifesto takes precedence.
