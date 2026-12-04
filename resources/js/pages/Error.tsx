interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <>
            <main className="flex min-h-screen flex-col items-center justify-center gap-4 px-6">
                <div className="flex items-center gap-4">
                    <h1 className="border-r border-zinc-300 pr-4 text-lg font-medium dark:border-zinc-700">
                        {error.status}
                    </h1>
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">{error.message}</p>
                </div>
                <a
                    href="/"
                    className="text-sm font-medium text-teal-700 underline underline-offset-4 dark:text-teal-300"
                >
                    Back to diagrams
                </a>
            </main>
        </>
    );
}
