import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DiffPreview, extractToolDiff } from "./DiffPreview";

describe("DiffPreview", () => {
  it("extracts Edit old_string/new_string diff counts", () => {
    const diff = extractToolDiff("Edit", {
      file_path: "src/app.ts",
      old_string: "const a = 1;\nconst b = 2;",
      new_string: "const a = 1;\nconst b = 3;\nconst c = 4;",
    });
    expect(diff).not.toBeNull();
    expect(diff?.added).toBe(2);
    expect(diff?.removed).toBe(1);
    expect(diff?.filePath).toBe("src/app.ts");
  });

  it("extracts apply_patch unified diff lines", () => {
    const diff = extractToolDiff("apply_patch", {
      patch: "@@ -1,2 +1,2 @@\n-old\n+new\n ctx",
    });
    expect(diff?.added).toBe(1);
    expect(diff?.removed).toBe(1);
    expect(diff?.lines.some((line) => line.kind === "hunk")).toBe(true);
  });

  it("extracts Write file content as additions", () => {
    const diff = extractToolDiff("Write", {
      file_path: "hello.txt",
      content: "line 1\nline 2",
    });
    expect(diff?.added).toBe(2);
    expect(diff?.removed).toBe(0);
  });

  it("renders collapsible preview when more than 6 lines", () => {
    render(
      <DiffPreview
        toolName="Write"
        toolInput={{ content: "1\n2\n3\n4\n5\n6\n7\n8" }}
      />,
    );
    expect(screen.getByText("+8")).toBeInTheDocument();
    expect(screen.getByText(/2 more lines/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /diff preview/i }));
    expect(screen.getByText("8")).toBeInTheDocument();
  });
});
