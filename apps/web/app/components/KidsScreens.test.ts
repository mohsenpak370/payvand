// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { KIDS_ANSWERS } from '#shared/kids'
import { useKidsMode } from '~/composables/useKidsMode'
import KidsAskCard from './KidsAskCard.vue'
import KidsExam from './KidsExam.vue'
import KidsPayCard from './KidsPayCard.vue'
import KidsSetup from './KidsSetup.vue'

const payment = vi.hoisted(() => ({ ask: vi.fn(), waitUntilPaid: vi.fn(), read: vi.fn(), pay: vi.fn() }))
vi.mock('~/composables/useKidsPayment', () => ({
  useKidsPayment: () => payment,
  kidsRefusalCode: (cause: { code?: string }) => cause.code ?? 'later'
}))

const examSounds = vi.hoisted(() => ({ playKidsPass: vi.fn(), playFailure: vi.fn() }))
vi.mock('~/composables/useTransactionSounds', () => ({
  useTransactionSounds: () => examSounds
}))

const UButton = defineComponent({
  props: { label: { type: String, default: '' }, disabled: Boolean, type: { type: String, default: 'button' } },
  setup: props => () => h('button', { type: props.type, disabled: props.disabled }, props.label)
})
const UAlert = defineComponent({
  props: { title: { type: String, default: '' } },
  setup: props => () => h('div', { role: 'alert' }, props.title)
})
const UInput = defineComponent({
  props: { modelValue: { type: String, default: '' } },
  emits: ['update:modelValue'],
  setup: (props, { emit }) => () => h('input', {
    value: props.modelValue,
    onInput: (event: Event) => emit('update:modelValue', (event.target as HTMLInputElement).value)
  })
})
const slot = { template: '<div><slot /></div>' }
const global = {
  stubs: { UButton, UAlert, UInput, UCard: slot, UFormField: slot, UIcon: true, QrScanner: true, PaymentQr: true },
  mocks: { $t: (key: string, params?: { amount?: string }) => params?.amount ? `${key}:${params.amount}` : key }
}

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('appT', (key: string) => key)
  useKidsMode().load()
  useKidsMode().start({ nickname: 'Sam', currency: 'usdc' })
  payment.ask.mockReset()
  payment.waitUntilPaid.mockReset()
  payment.read.mockReset()
  payment.pay.mockReset()
  examSounds.playKidsPass.mockReset()
  examSounds.playFailure.mockReset()
})
afterEach(() => vi.unstubAllGlobals())

const button = (screen: ReturnType<typeof mount>, label: string) =>
  screen.findAll('button').find(entry => entry.text().startsWith(label))!

describe('KidsExam', () => {
  const slug = 'what-is-money'
  const questions = [1, 2, 3].map(index => ({ id: `${slug}-q${index}`, prompt: `Q${index}`, choices: ['a', 'b', 'c'] }))
  const answers = KIDS_ANSWERS[slug]!

  it('keeps the right answers after a miss, asks the rest again, then passes', async () => {
    const exam = mount(KidsExam, { props: { slug, questions }, slots: { passed: 'NEXT' }, global })
    const pick = (question: number, option: number) =>
      exam.findAll('fieldset')[question]!.findAll('input')[option]!.setValue()
    expect(button(exam, 'kids.exam.submit').attributes('disabled')).toBeDefined()

    await pick(0, answers[0]!)
    await pick(1, answers[1]!)
    await pick(2, (answers[2]! + 1) % 3)
    await exam.trigger('submit')
    expect(exam.text()).toContain('kids.exam.failed')
    expect(exam.text()).not.toContain('NEXT')
    expect(useKidsMode().points.value).toBe(0)
    expect(examSounds.playFailure).toHaveBeenCalledTimes(1)
    expect(examSounds.playKidsPass).not.toHaveBeenCalled()

    await button(exam, 'kids.exam.retry').trigger('click')
    expect(exam.findAll('input:checked')).toHaveLength(2)
    await pick(2, answers[2]!)
    await exam.trigger('submit')
    expect(exam.text()).toContain('kids.exam.passed')
    expect(exam.text()).toContain('NEXT')
    expect(useKidsMode().points.value).toBe(10)
    expect(examSounds.playKidsPass).toHaveBeenCalledTimes(1)
    expect(examSounds.playFailure).toHaveBeenCalledTimes(1)
  })
})

describe('KidsSetup', () => {
  it('needs a nickname and a coin before it starts', async () => {
    const setup = mount(KidsSetup, { global })
    await setup.get('input').setValue('  Sam ')
    await setup.get('form').trigger('submit')
    expect(setup.emitted('start')).toBeUndefined()
    await setup.findAll('button').find(entry => entry.text().includes('EURC'))!.trigger('click')
    await setup.get('form').trigger('submit')
    expect(setup.emitted('start')).toEqual([[{ nickname: 'Sam', currency: 'eurc' }]])
  })
})

describe('KidsAskCard', () => {
  it('keeps the amount fixed while its code is being made', async () => {
    payment.ask.mockReturnValue(new Promise(() => {}))
    const card = mount(KidsAskCard, { props: { wallet: 'ME', currency: 'usdc' } as never, global })
    await button(card, 'kids.ask.make').trigger('click')
    await button(card, '5 USDC').trigger('click')
    expect(payment.ask).toHaveBeenCalledWith('ME', 'usdc', 1_000_000)
    expect(button(card, '1 USDC').attributes('aria-pressed')).toBe('true')
  })

  it('gives a badge for making a code, and another for getting paid', async () => {
    payment.ask.mockResolvedValue({ id: 'ID', seller: 'ME', reference: 'REF', currency: 'usdc', amount: 1_000_000 })
    let settle: (done: boolean) => void = () => {}
    payment.waitUntilPaid.mockReturnValue(new Promise<boolean>((resolve) => {
      settle = resolve
    }))
    const card = mount(KidsAskCard, { props: { wallet: 'ME', currency: 'usdc' } as never, global })
    await button(card, 'kids.ask.make').trigger('click')
    await flushPromises()
    expect(useKidsMode().progress.value.labs).toEqual(['payment-created'])

    settle(true)
    await flushPromises()
    expect(useKidsMode().progress.value.labs).toEqual(['payment-created', 'first-payment', 'payment-received'])
    expect(card.emitted('paid')).toHaveLength(1)
  })
})

describe('KidsPayCard', () => {
  const props = { wallet: { address: 'ME' }, currency: 'usdc', link: '/kids/practice?payment=x' } as never

  it('never pays a link by itself: it shows the amount and waits for one press', async () => {
    payment.read.mockResolvedValue({ seller: 'FRIEND', currency: 'usdc', amount: 2_000_000 })
    payment.pay.mockResolvedValue(undefined)
    const card = mount(KidsPayCard, { props, global })
    await flushPromises()
    expect(card.text()).toContain('2 USDC')
    expect(payment.pay).not.toHaveBeenCalled()
    const confirm = button(card, 'kids.pay.confirm')
    await Promise.all([confirm.trigger('click'), confirm.trigger('click')])
    await flushPromises()
    expect(payment.pay).toHaveBeenCalledTimes(1)
    expect(card.text()).toContain('kids.paid:2 USDC')
    expect(card.emitted('paid')).toHaveLength(1)
  })

  it('keeps the badge when the child leaves while it is paying', async () => {
    let settle = () => {}
    payment.read.mockResolvedValue({ seller: 'FRIEND', currency: 'usdc', amount: 2_000_000 })
    payment.pay.mockReturnValue(new Promise<void>((resolve) => {
      settle = resolve
    }))
    const card = mount(KidsPayCard, { props, global })
    await flushPromises()
    await button(card, 'kids.pay.confirm').trigger('click')
    card.unmount()
    settle()
    await flushPromises()
    expect(useKidsMode().progress.value.labs).toEqual(['first-payment', 'payment-paid'])
  })

  it('says why a code cannot be paid', async () => {
    payment.read.mockRejectedValue(Object.assign(new Error('x'), { code: 'otherCoin' }))
    const card = mount(KidsPayCard, { props, global })
    await flushPromises()
    expect(card.text()).toContain('kids.errors.otherCoin')
    expect(card.text()).not.toContain('kids.pay.confirm')
  })
})
