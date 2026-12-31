---
title: Blocks, slots and epochs
description: Solana groups time into slots and epochs.
chapter: 4
order: 1
emoji: ⏱️
words:
  - term: Slot
    meaning: A short window when one validator may make a block.
  - term: Epoch
    meaning: A longer group of slots, about one day.
questions:
  - id: blocks-slots-and-epochs-q1
    prompt: What is a slot?
    choices:
      - A day of the week
      - A short window when one validator may make a block
      - A kind of coin
  - id: blocks-slots-and-epochs-q2
    prompt: What is an epoch?
    choices:
      - A longer group of slots, about one day
      - One payment
      - A secret key
  - id: blocks-slots-and-epochs-q3
    prompt: Why do epochs exist?
    choices:
      - To make payments slower
      - To print new coins
      - To group time for staking and rewards
---

Solana keeps time in small pieces. A **slot** is a short window when one validator may make a block. Blocks hold transactions.

Many slots make an **epoch**. On devnet one epoch is a little over a day. Staking changes, rewards and validator schedules all happen around epoch boundaries.
