<script lang="ts">
	import EmailVerificationForm from '$lib/components/form/EmailVerificationForm.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { definedSessionContext } from '../../../lib/session/session.svelte';
	import { api } from '../../../convex/_generated/api';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();
</script>

<main class="flex-center">
	<div class="max-w-lg p-2">
		<hgroup class="mb-6 w-full">
			<h2 class="mb-1 text-xl font-semibold">Email verification</h2>
			<p class="max-w-md text-sm leading-6 tracking-tight text-neutral-100/50 italic">
				Please verify your email by entering the verification code sent to
				<span class="font-semibold text-neutral-200 not-italic">
					{session.user.email}
				</span>.
			</p>
		</hgroup>

		<EmailVerificationForm
			resend={async () => {
				await convexClient.mutation(api.user.account.sendVerifyCurrentEmailVerificationEmail, {
					sessionToken: session.token
				});
			}}
		/>
	</div>
</main>
