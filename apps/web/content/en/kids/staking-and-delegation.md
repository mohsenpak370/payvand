---
title: Staking and delegation
description: You can lend your stake weight to a validator with SOL.
chapter: 4
order: 4
emoji: 🌱
words:
  - term: Delegation
    meaning: Lending your stake weight to a validator.
  - term: Activate
    meaning: Start earning after the warmup time.
questions:
  - id: staking-and-delegation-q1
    prompt: What does delegating SOL mean?
    choices:
      - Sending it to a shop
      - Lending your stake weight to a validator
      - Deleting it
  - id: staking-and-delegation-q2
    prompt: Who keeps control of staked SOL?
    choices:
      - You, with your wallet
      - The validator
      - Another person
  - id: staking-and-delegation-q3
    prompt: How long does a new delegation take to become active?
    choices:
      - One second
      - One payment
      - About one epoch
---

**Delegation** means you choose a validator for your staked SOL. Your wallet still controls the SOL. The validator cannot spend it or take it.

A new delegation starts as **activating** and becomes active at the next epoch boundary. That can take a little over a day on devnet. In the staking lab you look at real validators and practise picking one, without moving any coins.

Active stake can earn **rewards**. The validator keeps a small part of them, called a **commission**. When you stop staking, the SOL cools down until the epoch ends. Then you can take it back.
