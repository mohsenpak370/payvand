/**
 * Whether this deployment has kids mode (plan 0035). Children only ever use
 * devnet, so the flag alone never opens it on another cluster.
 */
export function kidsModeOn(): boolean {
  const { kidsMode, cluster } = useRuntimeConfig().public
  return kidsMode === 'on' && cluster === 'devnet'
}
