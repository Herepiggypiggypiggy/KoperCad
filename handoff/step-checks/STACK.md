# Lesson-engine PR stack (merge order)

1. PR 3551 `claude/lesson-wait-for-next-1224` (head a95efc58): the card waits for Next.
2. PR 3595 `claude/step-checks-batch24-1224`: step checks from walks 24 to 26.
3. PR 3622 `claude/quiz-choose-again-1224`: "Choose again" beside the verdict.
4. PR 3648 `claude/walk8-step-checks-1225`: build 8 rows.
5. PR 3683 `claude/lesson-review-1225`: review page for missed questions.
6. PR 3852 `claude/lesson-progress-1225`: the My progress page.
7. `claude/lesson-notes-1225`: a note of the learner's own per step.

Separate, on main: 3755, 3779, 3805, 3899, 3944.

# Left for later

- A lesson quality warning for a step whose check is already true when it opens
  (walk: Keep the drive and the bypass apart step 7, Cogs step 4, Wire gaps
  Keep-clear, Hot spots switches). Wire gaps also says EMC is in the Cabinet bar; at
  that width it is under More.
- Certificate PDF per course, searching lessons by goal, a lesson editor.
- The page-list walk of alu-322 and the alu-323 and TIN fault walks fail on plain
  main too (not caused by 3551).
