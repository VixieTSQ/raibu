import { pushState } from "$app/navigation";
import { page } from "$app/state";
import { Machine, type MachineDefinition } from "$lib/notSoFiniteStateMachine.svelte";
import type { Plan } from "$lib/plan";
import type { StripeCheckout, StripeCheckoutSession } from "@stripe/stripe-js";

export type CheckoutSession = {
    clientSecret: string;
    checkout: StripeCheckout;
    session: StripeCheckoutSession;
};

type Variants = {
    plan: { plan: Plan, setSession: (session: StripeCheckoutSession) => void };
    billing: { plan: Plan, setSession: (session: StripeCheckoutSession) => void, checkoutSession: CheckoutSession };
    payment: { plan: Plan, checkoutSession: CheckoutSession };
};

const definition = {
    plan: {
        next(clientSecret: string, checkout: StripeCheckout) {
            const checkoutSession = {
                clientSecret,
                checkout,
                session: checkout.session()
            };
            checkout.on('change', this.setSession);

            pushState('', {
                ...page.state,
                checkoutSession: checkoutSession.session.id
            });

            return { name: 'billing', state: { plan: this.plan, setSession: this.setSession, checkoutSession } };
        },
    },
    billing: {
        next() {
            return { name: 'payment', state: { plan: this.plan, checkoutSession: this.checkoutSession } };
        },
        sessionUpdate(session: StripeCheckoutSession) {
            return {
                name: 'billing',
                state: {
                    plan: this.plan,
                    setSession: this.setSession,
                    checkoutSession: {
                        ...this.checkoutSession,
                        session
                    }
                }
            };

        }
    },
    payment: {
        sessionUpdate(session: StripeCheckoutSession) {
            return {
                name: 'payment',
                state: {
                    plan: this.plan,
                    checkoutSession: {
                        ...this.checkoutSession,
                        session
                    }
                }
            };
        }
    }
} as const satisfies MachineDefinition<Variants>;

export const create = (plan: Plan) => {
    const machine = new Machine<typeof definition, Variants>(
        {
            name: 'plan',
            state: {
                plan,
                setSession: (session) => {
                    if (machine.current.name !== "plan")
                        machine.current.sessionUpdate(session);
                }
            }
        },
        definition
    );

    return machine;
};