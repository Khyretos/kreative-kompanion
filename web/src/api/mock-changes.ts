// REVIEW-01 in the demo: the changes of "Write unit tests for ModuleLoader", as git would show them.
const CASES = ["loads a module by name", "finds a module next to the program", "says which file is missing", "loads a module only once", "unloads what it loaded",
  "keeps the order of the list", "skips a module that is switched off", "refuses a wrong version", "reports what a module needs", "stops on a circle", "loads again after an error"];

const test = (name: string, i: number): string[] => [
  `TEST_CASE("ModuleLoader ${name}", "[modules]") {`,
  `    TempModules dir{"case_${i + 1}"};`,
  `    dir.write("audio.kkm", kSample);`,
  "    ModuleLoader loader{dir.path()};",
  "",
  `    const auto result = loader.load("audio");`,
  "",
  "    REQUIRE(result.ok());",
  `    CHECK(loader.count() == ${1 + (i % 3)});`,
  "}",
];
const file = ["#include <catch2/catch_test_macros.hpp>", "", '#include "modules/ModuleLoader.h"', '#include "TempModules.h"', "", "using namespace engine;", "", 'static constexpr auto kSample = "name = audio";', ...CASES.flatMap(test)];

export const DEMO_PATCH = `diff --git a/tests/CMakeLists.txt b/tests/CMakeLists.txt
index 3b18e51..a4f0c1d 100644
--- a/tests/CMakeLists.txt
+++ b/tests/CMakeLists.txt
@@ -12,9 +12,10 @@ find_package(Catch2 3 REQUIRED)
 add_executable(engine_tests
     ConfigTests.cpp
     MathTests.cpp
+    ModuleLoaderTests.cpp
     SceneTests.cpp
 )
-target_link_libraries(engine_tests PRIVATE Catch2::Catch2WithMain)
+target_link_libraries(engine_tests PRIVATE engine_modules Catch2::Catch2WithMain)
${" "}
 include(Catch)
 catch_discover_tests(engine_tests)
diff --git a/tests/ModuleLoaderTests.cpp b/tests/ModuleLoaderTests.cpp
new file mode 100644
index 0000000..9f2c7aa
--- /dev/null
+++ b/tests/ModuleLoaderTests.cpp
@@ -0,0 +1,${file.length} @@
${file.map((l) => `+${l}`).join("\n")}
`;
/** The patch at a saved point of the demo: before the run nothing changed, after step 1 only the first file. */
export function demoPatchAt(label: string): string {
  if (label === "Before the run") return "";
  return label.startsWith("Step 1") ? DEMO_PATCH.slice(0, DEMO_PATCH.indexOf("diff --git", 1)) : DEMO_PATCH;
}
export const DEMO_BRANCH = "kompanion/write-unit-tests-for-moduleloader-7c21";

/** ?demo&review=notes: the worker ran out of rounds, and this is what the reviewer still had. */
export function demoReview(running: boolean): import("../views/changes").Review | null {
  if (running || new URLSearchParams(location.search).get("review") !== "notes") return null;
  return { round: 3, ok: false, notes: [
    { file: "tests/CMakeLists.txt", quote: "target_link_libraries(engine_tests PRIVATE engine_modules Catch2::Catch2WithMain)", text: "The task asks for tests only, but this also links a new library. Say why it is needed, or leave it out." },
    { file: "tests/ModuleLoaderTests.cpp", quote: "using namespace engine;", text: "Use the names you need instead of the whole namespace, as the other tests do." },
    { file: "tests/fixtures/modules/files-that-are-empty/a_module_file_without_any_content_at_all.kkmodule", text: "No test covers a module file that is empty." },
  ] };
}
