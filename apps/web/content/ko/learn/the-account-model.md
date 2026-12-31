---
title: 계정, 소유권, PDA
description: Solana의 모든 것은 다섯 개의 필드와 소유자가 있는 계정입니다. 프로그램이 상태를 갖지 않는 이유, PDA에 개인 키가 없는 이유, 토큰 잔액이 실제로 있는 곳을 설명합니다.
category: technical
order: 2
level: technical
publishedAt: 2026-11-11
updatedAt: 2026-11-11
---

Solana에는 전역 상태 객체도, 컨트랙트별 저장소도 없습니다. 있는 것은 **계정**이며, 네트워크가 기억하는 모든 데이터가 계정입니다.

## 다섯 개의 필드

모든 계정은 32바이트 주소로 식별되며 형태가 같습니다.

| 필드 | 의미 |
|---|---|
| `lamports` | lamport 단위의 잔액(1 SOL = 1,000,000,000) |
| `data` | 임의의 바이트. 프로그램의 상태 또는 코드 |
| `owner` | `data`를 수정하거나 `lamports`를 인출할 수 있는 프로그램 |
| `executable` | 이 계정이 프로그램을 담고 있는지 여부 |
| `rent_epoch` | 사용 중단됨. 렌트 면제 계정은 `u64::MAX`를 씀 |

두 가지 규칙으로 Solana 설계의 대부분이 설명됩니다.

1. **계정의 데이터를 수정하거나 lamport를 인출할 수 있는 것은 소유자 프로그램뿐입니다**. 쓰기 가능한 계정에 lamport를 *더하는* 것은 누구나 할 수 있습니다. 받는 사람의 프로그램이 관여하지 않아도 결제가 되는 이유입니다.
2. **계정의 크기는 만들 때 정해집니다**. 늘리려면 렌트 면제를 유지할 만큼의 lamport로 재할당해야 하며, 계정당 최대 **10 MiB**입니다.

## 렌트, 그리고 보증금이 있는 이유

데이터를 저장하려면 검증인의 실제 자원이 들므로, 계정은 돌려받을 수 있는 잔액을 가지고 있어야 합니다. 계산식은 `(data_size + 128) × 3,480 lamports × 2 years`입니다. 165바이트인 기본 토큰 계정에는 **2,039,280 lamport**(약 0.00204 SOL), 82바이트인 민트에는 **1,461,600**이 필요합니다.

지속적인 렌트 징수는 중단되었고, 지금은 돌려받을 수 있는 저장 보증금입니다. 계정을 닫으면 lamport가 돌아옵니다. 최신 숫자는 `getMinimumBalanceForRentExemption`으로 조회하세요.

## 프로그램은 상태를 갖지 않습니다

프로그램은 `executable = true`인 계정으로, 런타임이 실행할 수 있는 바이트코드(sBPF)로 작성됩니다. 명령이 건네준 계정에 대해서만 실행되며, 자신이 소유한 것만 바꿀 수 있습니다.

여기에 "스마트 컨트랙트 저장소"가 없는 이유입니다. 프로그램의 메모리는 전달받은 계정의 집합이고, 영구적인 상태는 프로그램이 소유한 별도의 **데이터 계정**에 있습니다. 프로그램이 상태를 갖지 않는다는 말은 바로 이 뜻입니다.

프로그램은 실행 가능 계정을 소유한 로더 프로그램을 통해 배포되고 업그레이드됩니다. 업그레이드 권한은 별도의 키이며, 그 관리권을 잃으면 프로그램을 고칠 수 없게 됩니다.

## PDA, 아무도 서명할 수 없는 주소

**프로그램 파생 주소**(PDA)는 `seeds + program_id + bump`로 계산한 뒤 **Ed25519 곡선 밖**에 있는지 확인합니다. 시드는 최대 16개, 각각 최대 32바이트입니다.

곡선 밖에 있다는 것이 핵심입니다. 그런 주소에는 대응하는 개인 키가 없으므로 일반 서명이 존재할 수 없습니다. 대신 프로그램 간 호출이 일어날 때 파생한 프로그램이 시드를 다시 건네면, 런타임이 그 해시가 PDA가 되는지 검증하고 **그 호출에 한해서만** 서명자 권한을 줍니다. 이것이 `invoke_signed`입니다.

프로그램이 키 없이 자금을 관리하는 방법입니다. Payvand의 월 예산도 이렇게 작동합니다. 충전 잔액은 프로그램이 소유한 PDA이므로 그 키를 가진 사람도 서버도 없으며, 쓰려면 프로그램 자체의 규칙을 충족해야 합니다.

사람들이 혼동하는 두 단계를 구분하세요. 주소를 *파생*하는 것은 순수한 계산이고, 그 주소에 계정을 *생성*하려면 lamport와 시스템 프로그램 명령이 필요합니다.

## 토큰 잔액이 실제로 있는 곳

서로 다른 것이 세 가지 있습니다.

- **민트 계정**은 토큰을 설명합니다. 공급량, `decimals`, 선택적인 민트 권한과 동결 권한입니다. 금액은 기본 단위로 저장되며 decimals는 표시에만 영향을 줍니다.
- **토큰 계정**은 정확히 한 민트의 단위를 담습니다. 그 안의 `owner` 필드는 토큰을 옮길 수 있는 권한자를 나타냅니다. 계정 자체는 토큰 프로그램(또는 Token-2022)이 소유합니다.
- **지갑 주소**는 보통 SOL을 담은 곡선 위의 키 쌍 계정일 뿐입니다. USDC가 있는 곳이 아닙니다.

**연관 토큰 계정**(ATA)은 지갑, 민트, 토큰 프로그램의 조합마다 정해진 표준 토큰 계정입니다. 결정적으로 파생되므로 누구나 찾을 수 있습니다. Token-2022 프로그램은 계정과 민트에 선택적 확장을 더해 이 모델을 넓힙니다. 확장에 따라 계정 크기가 바뀌고 송금 수수료나 이자 같은 기능이 추가됩니다.

## 쓰기 플래그가 처리량에 중요한 이유

런타임은 **Sealevel**로 트랜잭션을 병렬 실행합니다. 계정을 *읽기만* 하는 트랜잭션은 자유롭게 공유하지만, 같은 계정에 *쓰는* 트랜잭션은 차례대로 처리해야 합니다. 그래서 전역 카운터 하나처럼 쓰기가 몰리는 계정은 처리량의 병목이 되고, 나누어 둔 데이터 계정은 그렇지 않습니다.

이것은 세부 조정이 아니라 설계의 제약입니다. 상태를 큰 계정 하나에 두지 않고 이용자별, 민트별, 월별로 나누는 이유입니다.

## 출처

- [Accounts](https://solana.com/docs/core/accounts) · [Account structure](https://solana.com/docs/core/accounts/account-structure) · [Modification rules](https://solana.com/docs/core/accounts/modification-rules)
- [Programs](https://solana.com/docs/core/programs) · [Builtin programs](https://solana.com/docs/core/programs/builtin-programs)
- [PDAs](https://solana.com/docs/core/pda) · [PDA derivation](https://solana.com/docs/core/pda/pda-derivation) · [CPI](https://solana.com/docs/core/cpi)
- [Tokens](https://solana.com/docs/tokens) · [Token accounts](https://solana.com/docs/tokens/basics/create-token-account) · [Token-2022 extensions](https://solana.com/docs/tokens/extensions)
- [Anza: read-only accounts and Sealevel](https://docs.anza.xyz/implemented-proposals/readonly-accounts)
