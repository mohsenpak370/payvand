---
title: 블록, 슬롯, 에포크
description: Solana는 시간을 슬롯과 에포크로 나눠요.
chapter: 4
order: 1
emoji: ⏱️
words:
  - term: 슬롯
    meaning: 검증인 하나가 블록을 만들 수 있는 짧은 시간.
  - term: 에포크
    meaning: 슬롯을 많이 모은 긴 시간. 하루쯤 돼요.
questions:
  - id: blocks-slots-and-epochs-q1
    prompt: 슬롯은 무엇일까요?
    choices:
      - 일주일 중 하루
      - 검증인 하나가 블록을 만들 수 있는 짧은 시간
      - 코인의 한 종류
  - id: blocks-slots-and-epochs-q2
    prompt: 에포크는 무엇일까요?
    choices:
      - 슬롯을 많이 모은 긴 시간, 하루쯤
      - 결제 한 번
      - 비밀 키
  - id: blocks-slots-and-epochs-q3
    prompt: 에포크는 왜 있을까요?
    choices:
      - 결제를 느리게 하려고
      - 새 코인을 찍어 내려고
      - 스테이킹과 보상을 위해 시간을 묶으려고
---

Solana는 시간을 작은 조각으로 나눠요. **슬롯**은 검증인 하나가 블록을 만들 수 있는 짧은 시간이에요. 블록에는 트랜잭션이 담겨요.

슬롯이 많이 모이면 **에포크**가 돼요. devnet에서는 에포크 하나가 하루보다 조금 길어요. 스테이킹의 변경, 보상, 검증인의 순서는 모두 에포크가 바뀔 때쯤 정해져요.
