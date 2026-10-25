import * as React from "react";
import { cn } from "@/lib/utils";

function Input({ className, ...props }: React.ComponentProps<"input">) {
  return (
    <input
      className={cn(
        "h-8 w-full min-w-0 rounded-md border bg-panel px-2.5 text-sm outline-none placeholder:text-muted focus-visible:border-ring",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
