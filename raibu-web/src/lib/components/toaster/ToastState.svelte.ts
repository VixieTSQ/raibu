import { browser } from "$app/environment";
import { Context, useEventListener } from "runed"

declare const toastIdSymbol: unique symbol;
type ToastId = Number & typeof toastIdSymbol;

type ToastWithoutId =
    {
        title: string;
        heightPx: number | undefined;
    }
    & (
        | {
            type:
            | "normal"
            | "success"
            | "warning"
            | "error"
            | "info",
            expiration: { lengthMilliseconds: number, timeoutId: NodeJS.Timeout }
        }
        | {
            type: "promise"
        }
    );
export type Toast = {
    id: ToastId
} & ToastWithoutId;

type NormalToastOptions = {
    expirationMilliseconds?: number;
}

const defaultToastExpirationMilliseconds = 4000;

class ToastState {
    private isExpirationsPaused = browser ? document.hidden : false;
    private currentIncrementId = 0;
    #toasts: Toast[] = $state([]);

    public get toasts() {
        return this.#toasts;
    }

    public constructor() {
        useEventListener(
            () => document,
            "visibilitychange",
            () => document.hidden ?
                this.pauseExpirations() :
                this.playExpirations()
        );
    }

    private createId = (): ToastId => new Number(this.currentIncrementId += 1) as ToastId;
    private findToastIndex = (toastId: ToastId) => {
        const index = this.toasts.findIndex((toast) => toast.id === toastId);
        if (index === -1) return;

        return index;
    }

    private setExpirationTimeout = (toastId: ToastId, expirationMilliseconds: number) => {
        if (this.isExpirationsPaused) return { lengthMilliseconds: expirationMilliseconds, timeoutId: setTimeout(() => { }) };

        return {
            lengthMilliseconds: expirationMilliseconds,
            timeoutId: setTimeout(() => {
                const toastIndex = this.findToastIndex(toastId);
                if (toastIndex === undefined) {
                    console.warn(`Toast ${toastId.valueOf()} expiration timeout was not cancelled before dismissing`);

                    return;
                }

                this.#toasts.splice(toastIndex, 1);
            }, expirationMilliseconds)
        }
    }

    public pauseExpirations = () => {
        if (this.isExpirationsPaused) return;

        this.isExpirationsPaused = true;

        this.#toasts.forEach((toast) => {
            if (toast.type === "promise") return;

            clearTimeout(toast.expiration.timeoutId)
        });
    }
    public playExpirations = () => {
        if (!this.isExpirationsPaused) return;

        this.isExpirationsPaused = false;

        this.#toasts.forEach((toast) => {
            if (toast.type === "promise") return;

            toast.expiration = this.setExpirationTimeout(toast.id, toast.expiration.lengthMilliseconds);
        });
    }

    private replace = (toastId: ToastId, toast: ToastWithoutId) => {
        const index = this.findToastIndex(toastId);
        if (index === undefined) return false;

        {
            const oldToast = this.#toasts[index];

            if (oldToast.type !== 'promise') {
                clearTimeout(oldToast.expiration.timeoutId);
            }
        }

        this.#toasts[index] = { ...toast, id: toastId };

        return true
    }

    public dismiss = (toastId: ToastId) => {
        const toastIndex = this.findToastIndex(toastId);
        if (toastIndex === undefined) return false;

        const removedToast = this.#toasts.splice(toastIndex, 1)[0];
        if (removedToast.type !== 'promise') {
            clearTimeout(removedToast.expiration.timeoutId);
        }

        return true;
    }

    public setHeight = (toastId: ToastId, newHeightPx: number | undefined) => {
        const toastIndex = this.findToastIndex(toastId);
        if (toastIndex === undefined) return false;

        this.#toasts[toastIndex].heightPx = newHeightPx;

        return true;
    }

    private createNormalTypeCreator = (type: Exclude<Toast['type'], 'promise'>) => {
        return (title: string, { expirationMilliseconds = defaultToastExpirationMilliseconds }: NormalToastOptions) => {
            const id = this.createId();

            this.#toasts = [
                {
                    id,
                    type,
                    title,
                    heightPx: undefined,
                    expiration: this.setExpirationTimeout(id, expirationMilliseconds)
                },
                ...this.toasts
            ];
        }
    }

    public message = this.createNormalTypeCreator("normal");
    public success = this.createNormalTypeCreator("success");
    public warning = this.createNormalTypeCreator("warning");
    public error = this.createNormalTypeCreator("error");
    public info = this.createNormalTypeCreator("info");

    public promise = (
        promise: Promise<unknown>,
        {
            resultExpirationMilliseconds = defaultToastExpirationMilliseconds,
            finally: finallyCallback,
            loading = "Loading...",
            success = "Done!",
            error = "An unexpected error occurred. Please try again."
        }: {
            resultExpirationMilliseconds?: number,
            finally?: () => void,
            loading?: string,
            success?: string,
            error?: string
        }
    ) => {
        const id = this.createId();

        this.#toasts = [
            {
                id,
                type: "promise",
                title: loading,
                heightPx: undefined,
            },
            ...this.toasts
        ];

        promise
            .then(() => {
                this.replace(id, {
                    type: "success",
                    expiration: this.setExpirationTimeout(id, resultExpirationMilliseconds),
                    title: success,
                    heightPx: undefined,
                });
            })
            .catch((err) => {
                console.warn(err);

                this.replace(id, {
                    type: "error",
                    expiration: this.setExpirationTimeout(id, resultExpirationMilliseconds),
                    title: error,
                    heightPx: undefined,
                });
            })
            .finally(() => {
                if (finallyCallback === undefined) return;

                finallyCallback();
            })
    }
}

export const toasterContext = new Context<ToastState>("toast");

export const setupToasts = () => {
    toasterContext.set(new ToastState());
}
