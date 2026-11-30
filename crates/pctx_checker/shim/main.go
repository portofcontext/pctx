// Package main is the pctx checker shim: tsgo_check(request JSON) -> response JSON over cgo.
// Built by crates/pctx_checker/build.rs from inside the typescript-go module tree.
package main

/*
#include <stdlib.h>
*/
import "C"

import (
	"context"
	"fmt"
	"runtime/debug"
	"strings"
	"sync"
	"unsafe"

	"github.com/microsoft/typescript-go/internal/ast"
	"github.com/microsoft/typescript-go/internal/bundled"
	"github.com/microsoft/typescript-go/internal/collections"
	"github.com/microsoft/typescript-go/internal/compiler"
	"github.com/microsoft/typescript-go/internal/diagnostics"
	"github.com/microsoft/typescript-go/internal/diagnosticwriter"
	"github.com/microsoft/typescript-go/internal/json"
	"github.com/microsoft/typescript-go/internal/locale"
	"github.com/microsoft/typescript-go/internal/scanner"
	"github.com/microsoft/typescript-go/internal/tsoptions"
	"github.com/microsoft/typescript-go/internal/vfs/vfstest"
)

type sourceFile struct {
	Name    string `json:"name"`
	Content string `json:"content"`
}

type request struct {
	Files           []sourceFile                         `json:"files"`
	CompilerOptions *collections.OrderedMap[string, any] `json:"compiler_options"`
}

type diagnostic struct {
	File     *string `json:"file"`
	Line     *int    `json:"line"`
	Column   *int    `json:"column"`
	Code     int32   `json:"code"`
	Category string  `json:"category"`
	Message  string  `json:"message"`
}

type response struct {
	Diagnostics []diagnostic `json:"diagnostics"`
	Error       *string      `json:"error"`
}

var memoryLimit sync.Once

func check(req request) []diagnostic {
	fs := bundled.WrapFS(vfstest.FromMap[any](nil, true))
	names := make([]any, len(req.Files))
	for i, f := range req.Files {
		_ = fs.WriteFile(f.Name, f.Content)
		names[i] = f.Name
	}
	host := compiler.NewCompilerHost("/", fs, bundled.LibPath(), nil, nil)
	config := collections.NewOrderedMapWithSizeHint[string, any](2)
	config.Set("compilerOptions", req.CompilerOptions)
	config.Set("files", names)
	parsed := tsoptions.ParseJsonConfigFileContent(config, host, "/", nil, "/tsconfig.json", nil, nil, nil)
	program := compiler.NewProgram(compiler.ProgramOptions{Config: parsed, Host: host})

	ctx := context.Background()
	var all []*ast.Diagnostic
	for _, f := range req.Files {
		file := program.GetSourceFile(f.Name)
		all = append(all, program.GetSyntacticDiagnostics(ctx, file)...)
		all = append(all, program.GetSemanticDiagnostics(ctx, file)...)
	}

	out := make([]diagnostic, 0, len(all))
	for _, d := range all {
		var b strings.Builder
		diagnosticwriter.WriteFlattenedASTDiagnosticMessage(&b, d, "\n", locale.Default)
		r := diagnostic{Code: d.Code(), Category: category(d.Category()), Message: b.String()}
		if f := d.File(); f != nil {
			line, col := scanner.GetECMALineAndUTF16CharacterOfPosition(f, d.Pos())
			name, l, c := f.FileName(), line+1, int(col)+1
			r.File, r.Line, r.Column = &name, &l, &c
		}
		out = append(out, r)
	}
	return out
}

func category(c diagnostics.Category) string {
	switch c {
	case diagnostics.CategoryError:
		return "error"
	case diagnostics.CategoryWarning:
		return "warning"
	case diagnostics.CategorySuggestion:
		return "suggestion"
	}
	return "message"
}

//export tsgo_check
func tsgo_check(requestJSON *C.char) (result *C.char) {
	memoryLimit.Do(func() { debug.SetMemoryLimit(512 << 20) })
	var resp response
	defer func() {
		if r := recover(); r != nil {
			msg := fmt.Sprint("panic: ", r)
			resp = response{Error: &msg}
		}
		b, _ := json.Marshal(resp)
		result = C.CString(string(b))
	}()
	var req request
	if err := json.Unmarshal([]byte(C.GoString(requestJSON)), &req); err != nil {
		msg := err.Error()
		resp.Error = &msg
		return
	}
	resp.Diagnostics = check(req)
	return
}

//export tsgo_free
func tsgo_free(ptr *C.char) {
	C.free(unsafe.Pointer(ptr))
}

func main() {}
