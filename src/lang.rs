//! Languages: what each one's words and marks are, colouring a line at a time, and working out what a text is.
//! One reader serves nearly all of them, from the tables below. Markup and style sheets have their own.
use std::{collections::HashMap, sync::OnceLock};

pub const PLAIN: u8 = 0;
pub const KEY: u8 = 1;
pub const STR: u8 = 2;
pub const NUM: u8 = 3;
pub const COM: u8 = 4;
pub const FUN: u8 = 5;
pub const TYPE: u8 = 6;
pub const PROP: u8 = 7;
pub const PRE: u8 = 8;
/// For logs: an error, a warning, and what hardly matters.
pub const BAD: u8 = 9;
pub const WARN: u8 = 10;
pub const DIM: u8 = 11;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Text, Note, Code, Markup, Css, Diff, Tex, Log, /** Cells with a sign between them. */ Csv }

// What a language does besides words, strings and comments.
const NOCASE: u32 = 1;
/// `#include` and friends at the start of a line.
const HASH: u32 = 1 << 1;
/// `@name` is a decorator or annotation.
const AT: u32 = 1 << 2;
/// `$name` is a variable.
const VAR: u32 = 1 << 3;
/// Comments inside comments.
const NEST: u32 = 1 << 4;
/// A dash can be part of a name.
const DASH: u32 = 1 << 5;
/// A quote is doubled, not escaped with a backslash.
const DOUBLED: u32 = 1 << 6;
/// Rust: lifetimes, raw strings, attributes, macros.
const RUST: u32 = 1 << 7;
/// `name:` at the start of a line.
const COLON: u32 = 1 << 8;
/// `name =` at the start of a line.
const EQ: u32 = 1 << 9;
/// `[section]` at the start of a line.
const SECTION: u32 = 1 << 10;
/// A string before a colon is a name.
const KEYS: u32 = 1 << 11;
/// `%name%` or `%name`.
const PCT: u32 = 1 << 12;
/// A comment mark only counts at the start of a line.
const FIRST: u32 = 1 << 13;
/// A new block follows a colon at the end of a line.
pub const INDENT: u32 = 1 << 14;
/// `/pattern/` is a string where a value can stand.
const REGEX: u32 = 1 << 15;
/// Quotes after a letter are not strings (MATLAB, Haskell, VHDL).
const PRIME: u32 = 1 << 16;
/// `:name` is a symbol.
const SYM: u32 = 1 << 17;

pub struct Lang {
    pub id: &'static str, pub name: &'static str,
    /// File endings, then whole file names after a `/`.
    pub ext: &'static str,
    kw: &'static str, ty: &'static str, lit: &'static str,
    pub line: &'static [&'static str], pub block: &'static [(&'static str, &'static str)],
    /// Quotes that end with the line, and those that do not.
    q: &'static str, m: &'static [(&'static str, &'static str)],
    pub kind: Kind, pub flags: u32,
    /// The words of a language somebody made, with their colours.
    own: Option<&'static HashMap<&'static str, u8>>,
}
type Pairs = &'static [(&'static str, &'static str)];
const C1: &[&str] = &["//"];
const CB: Pairs = &[("/*", "*/")];
const H1: &[&str] = &["#"];
const TLF: &str = "true false null";
#[allow(clippy::too_many_arguments)]
const fn l(id: &'static str, name: &'static str, ext: &'static str, kw: &'static str, ty: &'static str, lit: &'static str, line: &'static [&'static str], block: Pairs, q: &'static str, m: Pairs, flags: u32) -> Lang { Lang { id, name, ext, kw, ty, lit, line, block, q, m, kind: Kind::Code, flags, own: None } }

const C_KW: &str = "auto break case const continue default do else enum extern for goto if inline register restrict return sizeof static struct switch typedef union volatile while _Alignas _Atomic _Generic _Noreturn _Static_assert _Thread_local";
const C_TY: &str = "void char short int long float double signed unsigned bool size_t ssize_t ptrdiff_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t FILE wchar_t BOOL DWORD WORD BYTE HANDLE HWND LPARAM WPARAM LRESULT";
const CPP_KW: &str = "alignas alignof and asm auto break case catch class concept const consteval constexpr constinit const_cast continue co_await co_return co_yield decltype default delete do dynamic_cast else enum explicit export extern final for friend goto if import inline module mutable namespace new noexcept not operator or override private protected public register reinterpret_cast requires return sizeof static static_assert static_cast struct switch template this thread_local throw try typedef typeid typename union using virtual volatile while";
const JS_KW: &str = "async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static super switch this throw try typeof var void while with yield";
const TS_KW: &str = "abstract as asserts async await break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface is keyof let module namespace new of override private protected public readonly return satisfies set static super switch this throw try type typeof unique var void while with yield";
const SQL_KW: &str = "add all alter and any as asc backup begin between by cascade case cast check column commit constraint create cross cube database declare default delete desc distinct drop else end except exec execute exists fetch first following for foreign from full function grant group having if in index inner insert intersect into is join key last left like limit natural next not null nulls of offset on only or order outer over partition preceding primary procedure recursive references replace returning returns revoke right rollback row rows schema select set some table temp temporary then to top trigger truncate union unique update use using values view when where while window with without";
const SQL_TY: &str = "int integer bigint smallint tinyint decimal numeric real float double precision char varchar nvarchar nchar text ntext blob date time datetime datetime2 timestamp timestamptz interval boolean bool bit money uuid uniqueidentifier json jsonb xml serial bigserial bytea clob number varchar2";
const VB_KW: &str = "addhandler addressof and andalso as byref byval call case catch class const continue declare default dim do each else elseif end endif enum erase error event exit explicit finally for friend function get gosub goto handles if implements imports in inherits interface is isnot let lib like loop me mod module mustinherit mustoverride mybase myclass namespace new next not of on operator option optional or orelse overloads overridable overrides paramarray preserve private property protected public raiseevent readonly redim rem removehandler resume return select set shadows shared static step stop structure sub synclock then throw to try until using wend when while with withevents writeonly xor";
const SH_KW: &str = "if then else elif fi for while until do done case esac in function select time return exit break continue local export readonly declare typeset unset shift trap source alias eval exec set coproc";
const PY_KW: &str = "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try type while with yield self cls";
const PAS_KW: &str = "absolute abstract and array as asm assembler begin case class const constructor contains default destructor dispinterface div do downto else end except exit export exports external file finalization finally for forward function goto if implementation implements in inherited initialization inline interface is label library message mod not object of on operator or out overload override package packed private procedure program property protected public published raise read record reintroduce repeat requires resourcestring set shl shr stdcall string then threadvar to try type unit until uses var virtual while with write xor";
const LISP_KW: &str = "and begin block car case catch cdr cond cons declare define define-macro define-record-type define-syntax defclass defconstant defgeneric defmacro defmethod defn defonce defpackage defparameter defprotocol defrecord defstruct deftype defun defvar delay do dolist dotimes else eval flet fn format funcall handler-case if import in-package int-map labels lambda let let* letfn letrec list loop macrolet multiple-value-bind ns or progn quasiquote quote recur require return return-from set! setf setq syntax-rules tagbody throw try unless unwind-protect use values when while";

static BUILT: &[Lang] = &[
    Lang { id: "note", name: "Note", ext: "md markdown mdown mkd", kw: "", ty: "", lit: "", line: &[], block: &[("<!--", "-->")], q: "", m: &[], kind: Kind::Note, flags: 0, own: None },
    Lang { id: "text", name: "Plain text", ext: "txt text nfo", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Text, flags: 0, own: None },
    l("actionscript", "ActionScript", "as mx", "as break case catch class const continue default delete do dynamic each else extends final finally for function get if implements import in include instanceof interface internal intrinsic is namespace native new override package private protected public return set static super switch this throw try typeof use var while with", "int uint Number String Boolean Array Object void", TLF, C1, CB, "\"'", &[], 0),
    l("ada", "Ada", "ada ads adb", "abort abs abstract accept access aliased all and array at begin body case constant declare delay delta digits do else elsif end entry exception exit for function generic goto if in interface is limited loop mod new not null of or others out overriding package pragma private procedure protected raise range record rem renames requeue return reverse select separate some subtype synchronized tagged task terminate then type until use when while with xor", "Integer Float Boolean Character String Natural Positive", "True False", &["--"], &[], "\"", &[], NOCASE | DOUBLED | PRIME),
    l("asm", "Assembly", "asm s nasm inc", "mov lea push pop call ret jmp je jne jz jnz jg jge jl jle ja jae jb jbe cmp test add sub mul imul div idiv inc dec and or xor not neg shl shr sal sar rol ror int syscall nop rep movsb movsd movzx movsx stosb lodsb cld std section segment global extern db dw dd dq resb resw resd resq equ times bits org proc endp end assume offset ptr byte word dword qword ldr str bl b bx mrs msr svc adr adrp stp ldp cbz cbnz", "eax ebx ecx edx esi edi esp ebp eip rax rbx rcx rdx rsi rdi rsp rbp rip r8 r9 r10 r11 r12 r13 r14 r15 ax bx cx dx al ah bl bh cl ch dl dh cs ds es fs gs ss xmm0 xmm1 xmm2 xmm3 x0 x1 x2 x3 x29 x30 sp lr pc", "", &[";", "//"], CB, "\"'", &[], NOCASE | PCT),
    l("asn1", "ASN.1", "asn asn1 mib", "ABSENT ALL ANY APPLICATION AUTOMATIC BEGIN BY CHOICE CLASS COMPONENT COMPONENTS DEFAULT DEFINED DEFINITIONS END ENUMERATED EXPLICIT EXPORTS FROM IMPLICIT IMPORTS OF OPTIONAL PRESENT PRIVATE SEQUENCE SET SIZE TAGS UNIVERSAL WITH", "BIT BOOLEAN INTEGER NULL OBJECT IDENTIFIER OCTET REAL STRING", "TRUE FALSE", &["--"], &[], "\"'", &[], DASH),
    l("autoit", "AutoIt", "au3", "and byref case const continuecase continueloop default dim do else elseif endfunc endif endselect endswitch endwith enum exit exitloop for func global if in local next not or redim return select static step switch then to until volatile wend while with", "", "true false", &[";"], &[("#cs", "#ce"), ("#comments-start", "#comments-end")], "\"'", &[], NOCASE | HASH | VAR | AT | DOUBLED),
    l("ahk", "AutoHotkey", "ahk ahk2", "and as break case catch class continue default else extends finally for global goto if in is isset local loop new not or return static super switch this throw try until while", "", "true false unset", &[";"], CB, "\"'", &[], NOCASE | HASH | PCT),
    l("avisynth", "AviSynth", "avs avsi", "try catch function global return last", "clip int float string bool val", "true false yes no", H1, &[("/*", "*/"), ("[*", "*]")], "\"", &[("\"\"\"", "\"\"\"")], NOCASE),
    l("baanc", "BaanC", "bc cln", "break case continue default else endcase endfor endfunction endif endselect endwhile extern for from function goto if on repeat return select selectdo selectempty selecteos set sql table then to until where while domain", "long double string boolean", "true false", &["|"], &[], "\"", &[], NOCASE | HASH | DOUBLED),
    l("bash", "Bash", "sh bash zsh ksh command /.bashrc /.bash_profile /.zshrc /.profile /PKGBUILD", SH_KW, "", "true false", H1, &[], "", &[("\"", "\""), ("'", "\x01'"), ("`", "`")], VAR | DASH),
    l("batch", "Batch", "bat cmd nt", "call cd chdir cls cmd color copy defined del dir do echo else endlocal equ erase errorlevel exist exit find findstr for geq goto gtr if in leq lss md mkdir move neq not off on path pause popd prompt pushd rd ren rename rmdir set setlocal shift start title type ver vol where xcopy robocopy timeout taskkill reg", "nul con", "", &["::", "rem ", "@rem "], &[], "\"", &[], NOCASE | PCT | FIRST | SYM | DOUBLED),
    l("basic", "BASIC", "bas bb bmx pb pbi", VB_KW, "integer long single double string boolean byte float", "true false", &["'", "rem ", ";"], &[], "\"", &[], NOCASE | DOUBLED),
    l("freebasic", "FreeBasic", "bi", VB_KW, "integer long single double string boolean byte ubyte short any ptr", "true false", &["'", "rem "], &[("/'", "'/")], "\"", &[], NOCASE | DOUBLED | HASH),
    l("c", "C", "c h", C_KW, C_TY, "true false NULL nullptr", C1, CB, "\"'", &[], HASH),
    l("csharp", "C#", "cs csx", "abstract as async await base break case catch checked class const continue default delegate do else enum event explicit extern finally fixed for foreach from get goto if implicit in init interface internal is join let lock namespace new operator orderby out override params partial private protected public readonly record ref required return sealed select set sizeof stackalloc static struct switch this throw try typeof unchecked unsafe using value var virtual volatile when where while with yield", "bool byte char decimal double dynamic float int long nint nuint object sbyte short string uint ulong ushort void", TLF, C1, CB, "\"'", &[("\"\"\"", "\"\"\""), ("$@\"", "\x01\""), ("@\"", "\x01\"")], HASH),
    l("cpp", "C++", "cpp cxx cc hpp hxx hh inl ipp ino cppm ixx", CPP_KW, C_TY, "true false nullptr NULL", C1, CB, "\"'", &[("R\"(", "\x01)\"")], HASH),
    l("caml", "Caml", "ml mli mll mly", "and as assert begin class constraint do done downto else end exception external for fun function functor if in include inherit initializer lazy let match method module mutable new nonrec object of open or private rec sig struct then to try type val virtual when while with", "int float string bool char unit list array option ref", "true false", &[], &[("(*", "*)")], "\"", &[], NEST | PRIME),
    l("clojure", "Clojure", "clj cljs cljc edn", LISP_KW, "", "true false nil", &[";"], &[], "", &[("\"", "\"")], DASH | SYM),
    l("cmake", "CMake", "cmake /CMakeLists.txt", "add_compile_definitions add_compile_options add_custom_command add_custom_target add_definitions add_dependencies add_executable add_library add_subdirectory add_test break cmake_minimum_required configure_file continue else elseif enable_testing endforeach endfunction endif endmacro endwhile execute_process export fetchcontent_declare file find_library find_package find_path find_program foreach function get_filename_component get_property get_target_property if include include_directories install link_directories link_libraries list macro math message option project return set set_property set_target_properties string target_compile_definitions target_compile_features target_compile_options target_include_directories target_link_libraries target_sources unset while", "PUBLIC PRIVATE INTERFACE REQUIRED COMPONENTS STATIC SHARED VERSION CACHE PARENT_SCOPE", "ON OFF TRUE FALSE", H1, &[("#[[", "]]")], "", &[("\"", "\"")], NOCASE | VAR),
    l("cobol", "COBOL", "cbl cob cpy cobol", "accept add alter call cancel close compute continue copy data delete display divide division else end end-evaluate end-if end-perform end-read environment evaluate exit file from giving go goback identification if initialize input inspect into is linkage merge move multiply next not occurs of open output perform pic picture procedure program program-id read redefines release replacing return rewrite run search section select set sort start stop string subtract then thru times to unstring until using value values varying when with working-storage write", "comp comp-3 binary display index pointer", "zero zeros zeroes space spaces high-values low-values true false", &["*>", "      *"], &[], "\"'", &[], NOCASE | DASH | DOUBLED),
    l("coffeescript", "CoffeeScript", "coffee litcoffee", "and break by catch class continue delete do else extends finally for if in instanceof is isnt loop new not of or return super switch then this throw try typeof unless until when while yield await", "", "true false null undefined yes no on off", H1, &[("###", "###")], "\"'", &[("\"\"\"", "\"\"\""), ("'''", "'''")], AT | REGEX),
    l("crystal", "Crystal", "cr", "abstract alias as begin break case class def do else elsif end ensure enum extend for fun if in include instance_sizeof lib macro module next of out pointerof private protected require rescue return select self sizeof struct super then type typeof union unless until when while with yield", "", "true false nil", H1, &[], "\"", &[], AT | SYM),
    l("csound", "Csound", "orc sco csd", "instr endin opcode endop if then else elseif endif goto igoto kgoto while do od until out outs in ins init sr kr ksmps nchnls 0dbfs", "", "", &[";", "//"], CB, "\"", &[], HASH),
    Lang { id: "css", name: "CSS", ext: "css", kw: "", ty: "", lit: "", line: &[], block: CB, q: "\"'", m: &[], kind: Kind::Css, flags: 0, own: None },
    Lang { id: "scss", name: "SCSS", ext: "scss sass less styl", kw: "", ty: "", lit: "", line: C1, block: CB, q: "\"'", m: &[], kind: Kind::Css, flags: 0, own: None },
    l("d", "D", "d di", "abstract alias align asm assert auto body break case cast catch class const continue debug default delegate delete deprecated do else enum export extern final finally for foreach foreach_reverse function goto if immutable import in inout interface invariant is lazy macro mixin module new nothrow out override package pragma private protected public pure ref return scope shared static struct super switch synchronized template this throw try typeid typeof union unittest version while with", "bool byte char creal dchar double float int long real short string ubyte uint ulong ushort void wchar wstring size_t", TLF, C1, &[("/*", "*/"), ("/+", "+/")], "\"'", &[("`", "\x01`")], AT),
    l("dart", "Dart", "dart", "abstract as assert async await base break case catch class const continue covariant default deferred do dynamic else enum export extends extension external factory final finally for get hide if implements import in interface is late library mixin new on operator part required rethrow return sealed set show static super switch sync this throw try typedef var when while with yield", "int double num bool String List Map Set Object void Future Stream", TLF, C1, CB, "\"'", &[("'''", "'''"), ("\"\"\"", "\"\"\"")], AT),
    Lang { id: "log", name: "Log", ext: "log", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Log, flags: 0, own: None },
    Lang { id: "csv", name: "CSV", ext: "csv", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Csv, flags: 0, own: None },
    Lang { id: "csv2", name: "CSV with semicolons", ext: "", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Csv, flags: 0, own: None },
    Lang { id: "tsv", name: "TSV (tabs)", ext: "tsv tab", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Csv, flags: 0, own: None },
    Lang { id: "psv", name: "CSV with bars", ext: "psv", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Csv, flags: 0, own: None },
    Lang { id: "diff", name: "Diff", ext: "diff patch", kw: "", ty: "", lit: "", line: &[], block: &[], q: "", m: &[], kind: Kind::Diff, flags: 0, own: None },
    l("docker", "Dockerfile", "dockerfile containerfile /Dockerfile /Containerfile", "add arg as cmd copy entrypoint env expose from healthcheck label maintainer onbuild run shell stopsignal user volume workdir", "", "", H1, &[], "\"'", &[], NOCASE | VAR | DASH),
    l("elixir", "Elixir", "ex exs", "after alias and case catch cond def defdelegate defexception defguard defimpl defmacro defmodule defp defprotocol defstruct do else end fn for if import in not or quote raise receive require rescue super throw try unless unquote use when with", "", "true false nil", H1, &[], "\"'", &[("\"\"\"", "\"\"\"")], AT | SYM),
    l("erlang", "Erlang", "erl hrl", "after and andalso begin bnot bor bsl bsr bxor case catch cond div end fun if let not of or orelse receive rem try when xor module export import define include record spec type behaviour", "", "true false undefined ok error", &["%"], &[], "\"'", &[], 0),
    l("escript", "ESCRIPT", "em src", "and break byref case const continue default do dowhile else elseif endcase enddowhile endenum endfor endforeach endfunction endif endprogram endwhile enum exit for foreach function if in include not or program repeat return to until use var while", "", "", C1, CB, "\"", &[], NOCASE),
    l("fsharp", "F#", "fs fsi fsx", "abstract and as assert base begin class default delegate do done downcast downto elif else end exception extern finally for fun function global if in inherit inline interface internal lazy let match member module mutable namespace new not of open or override private public rec return select static struct then to try type upcast use val void when while with yield", "int float string bool char unit list array option seq byte decimal obj", TLF, C1, &[("(*", "*)")], "\"", &[("\"\"\"", "\"\"\"")], HASH | PRIME),
    l("forth", "Forth", "fth 4th forth", "do loop +loop if else then begin until while repeat again case of endof endcase variable constant create does> dup drop swap over rot nip tuck cr emit type here allot immediate recurse exit leave", "", "", &["\\ "], &[("( ", ")")], "\"", &[], NOCASE | DASH),
    l("fortran", "Fortran", "f f77 f90 f95 f03 f08 for ftn", "allocatable allocate assign associate backspace block call case class close common contains continue cycle data deallocate default dimension do else elseif elsewhere end enddo endfile endif entry equivalence exit external forall format function go goto if implicit import in include inout inquire intent interface intrinsic kind module namelist none nullify only open operator optional out parameter pause pointer print private procedure program public pure read recursive result return rewind save select stop subroutine target then to type use where while write", "integer real double precision complex logical character", "", &["!"], &[], "\"'", &[], NOCASE | DOUBLED),
    l("gdscript", "GDScript", "gd", "and as assert await break breakpoint class class_name const continue elif else enum extends for func if in is match not or pass preload remote return self setget signal static super tool var while yield", "bool int float String Vector2 Vector3 Array Dictionary Node void", "true false null PI INF", H1, &[], "\"'", &[("\"\"\"", "\"\"\"")], AT | VAR | INDENT),
    l("shader", "GLSL / HLSL", "glsl vert frag geom comp hlsl fx fxh cg shader wgsl metal", "attribute break buffer case cbuffer centroid const continue default discard do else flat fn for highp if in inout layout let loop lowp mediump noperspective out override packoffset precision register return sample shared smooth static struct switch technique pass uniform var varying while", "void bool int uint float double half vec2 vec3 vec4 ivec2 ivec3 ivec4 uvec2 uvec3 uvec4 mat2 mat3 mat4 float2 float3 float4 float3x3 float4x4 int2 int3 int4 sampler2D samplerCube texture2D Texture2D SamplerState f32 i32 u32", "true false", C1, CB, "\"", &[], HASH | AT),
    l("go", "Go", "go /go.mod", "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var module require replace", "bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr any", "true false nil iota", C1, CB, "\"'", &[("`", "\x01`")], 0),
    l("graphql", "GraphQL", "graphql gql", "directive enum extend fragment implements input interface mutation on query scalar schema subscription type union", "ID Int Float String Boolean", TLF, H1, &[], "\"", &[("\"\"\"", "\"\"\"")], AT | VAR | COLON),
    l("groovy", "Groovy", "groovy gradle gvy /Jenkinsfile", "abstract as assert break case catch class const continue def default do else enum extends final finally for goto if implements import in instanceof interface native new package private protected public return static super switch synchronized this throw throws trait transient try var volatile while", "boolean byte char double float int long short void String", TLF, C1, CB, "\"'", &[("\"\"\"", "\"\"\""), ("'''", "'''")], AT),
    l("haskell", "Haskell", "hs lhs cabal", "as case class data default deriving do else family forall foreign hiding if import in infix infixl infixr instance let mdo module newtype of proc qualified rec then type where", "Int Integer Float Double Char String Bool Maybe Either IO", "True False", &["--"], &[("{-", "-}")], "\"", &[], NEST | PRIME),
    l("hollywood", "Hollywood", "hws", "and block break case const continue dim default do else elseif endblock endfunction endif endswitch endwhile fallthrough false for function global goto if in label local next not or repeat return step switch then to until while", "", "true false nil", &[";"], CB, "\"'", &[], NOCASE | AT),
    Lang { id: "html", name: "HTML", ext: "html htm xhtml shtml hta asp aspx jsp ejs hbs vue svelte astro cshtml razor", kw: "", ty: "", lit: "", line: &[], block: &[("<!--", "-->")], q: "\"'", m: &[], kind: Kind::Markup, flags: NOCASE, own: None },
    l("ini", "INI", "ini cfg conf inf desktop service editorconfig url gitconfig npmrc /.gitconfig /.editorconfig /.npmrc /.gitmodules", "", "", "true false yes no on off", &[";", "#"], &[], "\"", &[], EQ | SECTION | NOCASE | FIRST | DASH),
    l("inno", "Inno Setup", "iss isl", PAS_KW, "", "true false yes no", &[";", "//"], &[("{*", "*}")], "\"'", &[], NOCASE | SECTION | HASH | EQ | DOUBLED),
    l("java", "Java", "java jav", "abstract assert break case catch class const continue default do else enum exports extends final finally for goto if implements import instanceof interface module native new non-sealed package permits private protected public record requires return sealed static strictfp super switch synchronized this throw throws transient try var volatile when while yield", "boolean byte char double float int long short void String", TLF, C1, CB, "\"'", &[("\"\"\"", "\"\"\"")], AT),
    l("js", "JavaScript", "js mjs cjs jsx es6", JS_KW, "", "true false null undefined NaN Infinity", C1, CB, "\"'", &[("`", "`")], AT | REGEX),
    l("json", "JSON", "json jsonl ndjson jsonc json5 webmanifest geojson ipynb har code-workspace /.babelrc /.eslintrc /.prettierrc /composer.lock", "", "", "true false null", C1, CB, "\"'", &[], KEYS),
    l("julia", "Julia", "jl", "abstract baremodule begin break catch const continue do else elseif end export finally for function global if import in isa let local macro module mutable primitive quote return struct try type using where while", "Int Int64 Float64 String Bool Char Array Vector Matrix Any Nothing", "true false nothing missing", H1, &[("#=", "=#")], "\"", &[("\"\"\"", "\"\"\"")], AT | PRIME | SYM),
    l("kix", "KIXtart", "kix", "and break call case cd cls color continue copy debug del dim display do else endif endfunction endselect exit for function get global gosub goto if loop md move next not or password play quit rd redim return run select set setl settime shell sleep step to until use while", "", "", &[";"], CB, "\"'", &[], NOCASE | VAR | AT),
    l("kotlin", "Kotlin", "kt kts", "abstract actual annotation as break by catch class companion const constructor continue crossinline data do else enum expect external final finally for fun get if import in infix init inline inner interface internal is lateinit noinline object open operator out override package private protected public reified return sealed set super suspend tailrec this throw try typealias val value var vararg when where while", "Any Boolean Byte Char Double Float Int Long Nothing Short String Unit List Map Set Array", TLF, C1, CB, "\"'", &[("\"\"\"", "\"\"\"")], AT | NEST),
    l("lisp", "Lisp", "lisp lsp cl el fas", LISP_KW, "", "t nil", &[";"], &[("#|", "|#")], "", &[("\"", "\"")], DASH | NOCASE | SYM),
    l("lua", "Lua", "lua rockspec", "and break do else elseif end for function goto if in local not or repeat return then until while", "", "true false nil self", &["--"], &[("--[[", "]]"), ("--[=[", "]=]")], "\"'", &[("[[", "\x01]]"), ("[=[", "\x01]=]")], 0),
    l("makefile", "Makefile", "mk mak make /Makefile /GNUmakefile /makefile", "define else endef endif export ifdef ifeq ifndef ifneq include override unexport vpath", "", "", H1, &[], "\"'", &[], VAR | COLON | EQ | DASH),
    l("matlab", "MATLAB", "m mlx octave", "break case catch classdef continue else elseif end end_try_catch endfor endfunction endif endwhile enumeration events for function global if methods otherwise parfor persistent properties return spmd switch try until while", "", "true false pi inf nan eps", &["%", "..."], &[("%{", "%}")], "\"'", &[], PRIME | DOUBLED),
    l("mmixal", "MMIXAL", "mms", "LOC GREG IS BYTE WYDE TETRA OCTA TRAP SET JMP PUSHJ POP LDA LDB LDO STB STO ADD SUB MUL DIV CMP BZ BNZ BN BP PBZ PBNZ GO GET PUT", "", "", &["%", "*"], &[], "\"'", &[], VAR),
    l("nim", "Nim", "nim nims nimble", "addr and as asm bind block break case cast concept const continue converter defer discard distinct div do elif else end enum except export finally for from func if import in include interface is isnot iterator let macro method mixin mod nil not notin object of or out proc ptr raise ref return shl shr static template try tuple type using var when while xor yield", "int int8 int16 int32 int64 uint float float32 float64 bool char string seq array void", "true false nil", H1, &[("#[", "]#")], "\"'", &[("\"\"\"", "\"\"\"")], NEST | INDENT),
    l("nix", "Nix", "nix", "assert else if in inherit let or rec then with", "", "true false null", H1, CB, "\"", &[("''", "''")], DASH),
    l("nsis", "NSIS", "nsi nsh", "abort call copyfiles createdirectory createshortcut delete deleteregkey deleteregvalue detailprint exec execwait exit file filewrite function functionend goto ifcmp iferrors iffileexists include insertmacro installdir intcmp intop macro macroend messagebox name nop outfile page pop push quit readregstr rename requestexecutionlevel return rmdir section sectionend sectiongroup setoutpath sleep strcmp strcpy strlen uninstpage var writeregdword writeregstr writeuninstaller", "", "true false", &[";", "#"], CB, "\"'`", &[], NOCASE | VAR),
    l("objc", "Objective-C", "mm", CPP_KW, "void char short int long float double signed unsigned bool BOOL id instancetype NSString NSArray NSDictionary NSInteger NSUInteger CGFloat", "YES NO nil NULL true false self super", C1, CB, "\"'", &[], HASH | AT),
    l("odin", "Odin", "odin", "bit_set break case cast context continue defer distinct do dynamic else enum fallthrough for foreign if import in map matrix not_in or_else or_return package proc return struct switch transmute union using when where", "bool int i8 i16 i32 i64 uint u8 u16 u32 u64 f32 f64 string rune rawptr any", "true false nil", C1, CB, "\"'", &[("`", "\x01`")], HASH | AT | NEST),
    l("pascal", "Pascal", "pas pp p dpr dpk lpr dfm", PAS_KW, "integer cardinal longint smallint shortint byte word real single double extended currency boolean char ansistring widestring pointer variant", "true false nil", C1, &[("{", "}"), ("(*", "*)")], "'", &[], NOCASE | DOUBLED),
    l("perl", "Perl", "pl pm t plx cgi", "and bless chomp cmp continue defined delete die do each else elsif eq eval exists exit for foreach ge given goto grep gt if join keys last le local lt map my ne next no not open or our package pop print printf push redo ref require return reverse say scalar shift sort splice split sprintf sub tie undef unless unshift until use values wantarray warn when while xor", "", "", H1, &[("=pod", "=cut"), ("=head1", "=cut")], "\"'`", &[], VAR | AT | PCT | REGEX),
    l("php", "PHP in text", "phps", "abstract and as break callable case catch class clone const continue declare default do echo else elseif empty enddeclare endfor endforeach endif endswitch endwhile enum extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset list match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield", "array bool float int iterable mixed never object string void self parent", "true false null", &["//", "#"], CB, "\"'", &[], VAR | NOCASE),
    Lang { id: "phtml", name: "PHP", ext: "php php3 php4 php5 phtml", kw: "", ty: "", lit: "", line: &[], block: &[("<!--", "-->")], q: "\"'", m: &[], kind: Kind::Markup, flags: NOCASE, own: None },
    l("postscript", "PostScript", "ps eps", "def begin end dict dup exch pop add sub mul div idiv mod neg if ifelse for repeat loop exit forall moveto lineto curveto closepath stroke fill show showpage gsave grestore translate rotate scale setfont scalefont findfont setlinewidth setgray setrgbcolor newpath bind load store put get array string roll copy index", "", "true false null", &["%"], &[], "", &[("(", ")")], 0),
    l("powershell", "PowerShell", "ps1 psm1 psd1", "begin break catch class continue data define do dynamicparam else elseif end enum exit filter finally for foreach from function hidden if in param process return static switch throw trap try until using var while workflow", "", "", H1, &[("<#", "#>")], "\"'", &[("@\"", "\"@"), ("@'", "\x01'@")], NOCASE | VAR | DASH),
    l("prolog", "Prolog", "pro prolog plg", "is mod rem not dynamic module use_module discontiguous class predicates clauses facts goal implement endclass end", "", "true false fail", &["%"], CB, "\"'", &[], 0),
    l("properties", "Properties", "properties env gitignore gitattributes dockerignore /.env /.gitignore /.gitattributes /.dockerignore", "", "", "true false", &["#", "!", ";"], &[], "\"", &[], EQ | COLON | FIRST | DASH),
    l("protobuf", "Protocol Buffers", "proto", "enum extend extensions import map message oneof option optional package public repeated required reserved returns rpc service stream syntax to weak", "bool bytes double fixed32 fixed64 float int32 int64 sfixed32 sfixed64 sint32 sint64 string uint32 uint64", "true false", C1, CB, "\"'", &[], 0),
    l("python", "Python", "py pyw pyi pyx gyp /SConstruct /SConscript", PY_KW, "int float str bool bytes list dict set tuple object type", "True False None NotImplemented __name__ __file__", H1, &[], "\"'", &[("\"\"\"", "\"\"\""), ("'''", "'''")], AT | INDENT),
    l("r", "R", "r rmd rprofile", "break else for function if in next repeat return while library require source", "", "TRUE FALSE NULL NA NaN Inf", H1, &[], "\"'`", &[], 0),
    l("raku", "Raku", "raku rakumod p6 pm6", "class default do else elsif for gather given grammar has if is last loop make method module multi my next our package proto regex repeat require return role rule say self sub submethod take token try unless until use when while with without", "Int Str Num Bool Array Hash Any", "True False Nil", H1, &[("#`(", ")")], "\"'", &[], VAR | AT | DASH),
    l("rebol", "REBOL", "r2 r3 reb red", "any all if either else while until loop repeat foreach forall func function does has make copy to return break print prin probe parse do load save read write view layout", "integer! string! block! decimal! logic! word!", "true false none on off yes no", &[";"], &[], "\"", &[("{", "}")], NOCASE | DASH),
    l("registry", "Registry", "reg", "", "dword hex", "", &[";"], &[], "\"", &[], EQ | SECTION | NOCASE | KEYS),
    l("rc", "Resource file", "rc rc2 dlg", "ACCELERATORS AUTOCHECKBOX AUTORADIOBUTTON BEGIN BITMAP BLOCK CAPTION CHECKBOX COMBOBOX CONTROL CTEXT CURSOR DEFPUSHBUTTON DIALOG DIALOGEX DISCARDABLE EDITTEXT END FONT GROUPBOX ICON LANGUAGE LISTBOX LTEXT MENU MENUITEM MOVEABLE POPUP PUSHBUTTON PURE RADIOBUTTON RCDATA RTEXT SEPARATOR STRINGTABLE STYLE EXSTYLE VALUE VERSIONINFO", "", "", C1, CB, "\"", &[], HASH | DOUBLED),
    l("ruby", "Ruby", "rb rbw rake gemspec ru podspec /Rakefile /Gemfile /Vagrantfile /Podfile", "alias and begin break case class def defined? do else elsif end ensure extend for if in include module next not or private protected public raise redo require require_relative rescue retry return self super then undef unless until when while yield attr_accessor attr_reader attr_writer", "", "true false nil", H1, &[("=begin", "=end")], "\"'`", &[], AT | VAR | SYM | REGEX),
    l("rust", "Rust", "rs ron", "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait type union unsafe use where while yield macro_rules", "bool char str i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 String Vec Option Result Box", "true false None Some Ok Err", C1, CB, "", &[("\"", "\"")], RUST | NEST),
    l("sas", "SAS", "sas", "data set run proc quit if then else do end by where keep drop rename input output infile file put length format informat label array retain merge update class var model table tables title footnote libname filename options let macro mend include to while until return goto", "", "", &["*"], CB, "\"'", &[], NOCASE | PCT | FIRST),
    l("scala", "Scala", "scala sc sbt", "abstract case catch class def derives do else end enum export extends extension final finally for forSome given if implicit import inline lazy match new object open opaque override package private protected return sealed super then this throw trait transparent try type using val var while with yield", "Any AnyRef Boolean Byte Char Double Float Int Long Nothing Short String Unit List Map Option Seq Set", "true false null None Some", C1, CB, "\"'", &[("\"\"\"", "\"\"\"")], AT | NEST),
    l("scheme", "Scheme", "scm ss sld rkt", LISP_KW, "", "", &[";"], &[("#|", "|#")], "", &[("\"", "\"")], DASH),
    l("smalltalk", "Smalltalk", "st", "self super thisContext ifTrue ifFalse whileTrue whileFalse do collect select reject inject value new subclass", "", "true false nil", &[], &[("\"", "\"")], "'", &[], DOUBLED | HASH),
    l("solidity", "Solidity", "sol", "abstract anonymous as assembly break calldata catch constant constructor continue contract delete do else emit enum error event external fallback final for function if immutable import indexed interface internal is library mapping memory modifier new override payable pragma private public pure receive return returns revert storage struct this throw try type unchecked using view virtual while", "address bool bytes bytes32 int int256 string uint uint8 uint256", "true false wei gwei ether", C1, CB, "\"'", &[], 0),
    l("spice", "SPICE", "scp cir ckt sp", ".ac .dc .end .ends .include .lib .model .op .options .param .plot .print .probe .subckt .temp .tran", "", "", &["*", ";"], &[], "\"'", &[], NOCASE | FIRST),
    l("sql", "SQL", "sql ddl dml pgsql psql mysql", SQL_KW, SQL_TY, "true false", &["--", "#"], CB, "", &[("'", "\x02'"), ("\"", "\x02\""), ("`", "\x01`")], NOCASE | AT),
    l("swift", "Swift", "swift", "actor any as associatedtype async await break case catch class continue convenience default defer deinit do else enum extension fallthrough fileprivate final for func get guard if import in indirect infix init inout internal is isolated lazy let mutating nonisolated open operator optional override postfix precedencegroup prefix private protocol public repeat required rethrows return self Self set some static struct subscript super switch throw throws try typealias unowned var weak where while willSet didSet", "Any Array Bool Character Dictionary Double Float Int Int32 Int64 Optional Set String UInt Void", "true false nil", C1, CB, "\"", &[("\"\"\"", "\"\"\"")], AT | HASH | NEST),
    l("tcl", "Tcl", "tcl tk itcl", "after append apply array bind break button canvas catch close concat continue else elseif error eval exec exit expr fconfigure file flush for foreach format frame gets global grid if incr info join label lappend lindex list llength lrange lreplace lsearch lset lsort namespace open pack package proc puts read regexp regsub rename return scan set source split string subst switch then trace unset update uplevel upvar variable vwait while", "", "", H1, &[], "\"", &[], VAR),
    l("terraform", "Terraform", "tf tfvars hcl nomad", "data for_each if in for locals module output provider resource terraform variable dynamic moved import depends_on lifecycle count", "string number bool list map set object any", TLF, &["#", "//"], CB, "\"", &[], EQ | DASH),
    Lang { id: "tex", name: "TeX / LaTeX", ext: "tex latex sty cls bib ltx", kw: "", ty: "", lit: "", line: &["%"], block: &[], q: "", m: &[], kind: Kind::Tex, flags: 0, own: None },
    l("toml", "TOML", "toml /Cargo.lock /poetry.lock /Pipfile", "", "", "true false inf nan", H1, &[], "\"'", &[("\"\"\"", "\"\"\""), ("'''", "\x01'''")], EQ | SECTION | DASH),
    l("txt2tags", "txt2tags", "t2t", "", "", "", &["%"], &[], "", &[], FIRST),
    l("ts", "TypeScript", "ts tsx mts cts", TS_KW, "any bigint boolean never number object string symbol unknown Array Promise Record Partial", "true false null undefined NaN Infinity", C1, CB, "\"'", &[("`", "`")], AT | REGEX),
    l("v", "V", "vv vsh", "as asm assert atomic break const continue defer else enum fn for global go goto if import in interface is lock match module mut or pub return rlock select shared spawn static struct type typeof union unsafe volatile", "bool byte rune string int i8 i16 i64 u8 u16 u32 u64 f32 f64 voidptr", "true false none", C1, CB, "\"'`", &[], AT | VAR | NEST),
    l("vb", "Visual Basic", "vb vbs frm", VB_KW, "boolean byte char date decimal double integer long object sbyte short single string uinteger ulong ushort variant", "true false nothing null empty", &["'", "rem "], &[], "\"", &[], NOCASE | HASH | DOUBLED),
    l("verilog", "Verilog", "v sv vh svh", "always always_comb always_ff always_latch and assign automatic begin buf case casex casez class clocking constraint cover default defparam disable else end endcase endclass endfunction endgenerate endinterface endmodule endpackage endproperty endtask enum event extends final for force forever fork function generate genvar if import initial inout input interface join localparam modport module nand negedge new nor not or output package parameter posedge primitive property pure rand release repeat return specify struct super task this typedef union unique virtual wait while xnor xor", "bit byte int integer logic longint real reg shortint signed string supply0 supply1 time tri unsigned wire", "", C1, CB, "\"", &[], VAR | PRIME),
    l("vhdl", "VHDL", "vhd vhdl", "abs access after alias all and architecture array assert attribute begin block body buffer bus case component configuration constant disconnect downto else elsif end entity exit file for function generate generic group guarded if impure in inertial inout is label library linkage literal loop map mod nand new next nor not null of on open or others out package port postponed procedure process pure range record register reject rem report return rol ror select severity shared signal sla sll sra srl subtype then to transport type unaffected units until use variable wait when while with xnor xor", "bit bit_vector boolean character integer natural positive real std_logic std_logic_vector std_ulogic string time unsigned signed", "true false", &["--"], CB, "\"", &[], NOCASE | PRIME | DOUBLED),
    Lang { id: "xml", name: "XML", ext: "xml xsd xsl xslt xaml svg rss atom plist csproj vbproj fsproj vcxproj props targets resx config manifest nuspec wxs kml gpx dtd ui qrc rdf sln slnx", kw: "", ty: "", lit: "", line: &[], block: &[("<!--", "-->")], q: "\"'", m: &[], kind: Kind::Markup, flags: 0, own: None },
    l("yaml", "YAML", "yaml yml clang-format /.clang-format /.clang-tidy", "", "", "true false null yes no on off ~", H1, &[], "\"'", &[], COLON | DASH),
    l("zig", "Zig", "zig zon", "addrspace align allowzero and anyframe anytype asm async await break callconv catch comptime const continue defer else enum errdefer error export extern fn for if inline linksection noalias noinline nosuspend opaque or orelse packed pub resume return struct suspend switch test threadlocal try union unreachable usingnamespace var volatile while", "bool f32 f64 i8 i16 i32 i64 isize u8 u16 u32 u64 usize void type noreturn anyerror anyopaque", "true false null undefined", C1, &[], "\"'", &[], AT),
];

/// The languages of Zakki, then those that people made. A place in the list always means the same language.
pub struct All;
pub static LANGS: All = All;
static MORE: std::sync::atomic::AtomicPtr<&'static [Lang]> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
impl std::ops::Deref for All { type Target = [Lang]; fn deref(&self) -> &[Lang] { let p = MORE.load(std::sync::atomic::Ordering::Acquire); if p.is_null() { BUILT } else { unsafe { *p } } } }
#[derive(Default, Debug, Clone)]
pub struct Own { pub name: String, pub ext: String, pub nocase: bool, pub line: Vec<String>, pub block: Vec<(String, String)>, /** How it starts, how it ends, and whether something can make the end not count. */ pub quotes: Vec<(String, String, bool)>, /** With the list it is in, 1 to 8. */ pub words: Vec<(String, usize)> }
/// Adds languages, or puts a new one in the place of an old one of the same name. What was there stays in memory, because lines may still be coloured by it.
pub fn add_own(v: Vec<Own>) {
    fn s(t: String) -> &'static str { Box::leak(t.into_boxed_str()) }
    // SAFETY: a Lang is only references to things that are never let go of, so copying one is fine.
    let mut all: Vec<Lang> = LANGS.iter().map(|l| unsafe { std::ptr::read(l) }).collect();
    for o in v {
        let id = format!("own:{}", o.name.to_lowercase());
        let words: HashMap<&'static str, u8> = o.words.iter().rev().map(|(w, k)| (s(if o.nocase { w.to_ascii_lowercase() } else { w.clone() }), [KEY, TYPE, FUN, PROP, PRE, NUM, STR, COM][(k - 1) % 8])).collect();
        let dash = o.words.iter().any(|w| w.0.trim_matches('-').contains('-'));
        let l = Lang {
            id: s(id.clone()), name: s(o.name), ext: s(o.ext), kw: "", ty: "", lit: "", line: Vec::leak(o.line.into_iter().map(s).collect()), block: Vec::leak(o.block.into_iter().take(30).map(|(a, b)| (s(a), s(b))).collect()), q: "",
            m: Vec::leak(o.quotes.into_iter().map(|(a, b, esc)| (s(a), s(if esc { b } else { format!("\x01{b}") }))).collect()), kind: Kind::Code, flags: if o.nocase { NOCASE } else { 0 } | if dash { DASH } else { 0 }, own: Some(Box::leak(Box::new(words))),
        };
        match all.iter().position(|x| x.id == id) { Some(i) => all[i] = l, None => all.push(l) }
    }
    MORE.store(Box::leak(Box::new(Vec::leak(all) as &'static [Lang])), std::sync::atomic::Ordering::Release);
}
/// Reads every language file in a folder. Says how many languages were in them.
pub fn load_own(dir: &std::path::Path) -> usize {
    let v: Vec<Own> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"))).filter_map(|f| std::fs::read(f.path()).ok()).flat_map(|b| crate::npp::languages(&crate::enc::read(&b, None).buf.all())).collect();
    let n = v.len();
    if n > 0 { add_own(v); }
    n
}
/// Words that the language itself has.
/// The quotes that start a text in this language, without those that can also be something else.
pub fn quotes(i: usize) -> String { let l = &LANGS[i]; l.q.chars().filter(|c| *c != '\'' || l.flags & (RUST | PRIME) == 0).collect() }
pub fn known(i: usize) -> Vec<&'static str> { words(i).keys().copied().collect() }
pub fn by_id(id: &str) -> usize { LANGS.iter().position(|l| l.id == id).unwrap_or(1) }
/// What stands between the cells of a table file.
pub fn sep(i: usize) -> u8 { match LANGS[i].id { "csv2" => b';', "tsv" => b'\t', "psv" => b'|', _ => b',' } }
fn by_sep(c: u8) -> usize { by_id(match c { b';' => "csv2", b'\t' => "tsv", b'|' => "psv", _ => "csv" }) }
/// What a language is called. Only those that are no names of their own are translated.
pub fn name(i: usize) -> &'static str {
    use crate::words::tr;
    match LANGS[i].name { "Note" => tr("Note||kind of text"), "Plain text" => tr("Plain text"), "Log" => tr("Log||kind of file"), "CSV with semicolons" => tr("CSV with semicolons"), "TSV (tabs)" => tr("TSV (tabs)"), "CSV with bars" => tr("CSV with bars"), n => n }
}
pub const NOTE: usize = 0;
pub const TEXT: usize = 1;
/// From a fence in a note: an id, a name or a file ending.
pub fn by_word(w: &str) -> usize {
    let w = w.trim().to_lowercase();
    LANGS.iter().position(|l| l.id == w || l.name.to_lowercase() == w).or_else(|| LANGS.iter().position(|l| l.ext.split(' ').any(|e| e == w))).filter(|i| *i != NOTE && *i < 128).unwrap_or(TEXT)
}
/// What a file's name says it is, then its first line.
pub fn by_file(name: &str, first: &str) -> Option<usize> {
    // A language somebody made comes before Zakki's own.
    if let Some((_, e)) = name.rsplit_once('.').filter(|_| LANGS.len() > BUILT.len()) { let e = e.to_lowercase(); if let Some(i) = (BUILT.len()..LANGS.len()).find(|i| LANGS[*i].ext.split(' ').any(|x| x == e)) { return Some(i); } }
    if let Some(i) = LANGS.iter().position(|l| l.ext.split(' ').any(|e| e.strip_prefix('/').is_some_and(|e| e.eq_ignore_ascii_case(name)))) { return Some(i); }
    if let Some((stem, e)) = name.rsplit_once('.') {
        let e = e.to_lowercase();
        // Two languages use .m; the first line tells them apart.
        if e == "m" && (first.starts_with('#') || first.starts_with("//") || first.starts_with('@')) { return Some(by_id("objc")); }
        if e == "csv" && !first.is_empty() { return Some(by_sep(crate::code::separator(first))); }
        if let Some(i) = LANGS.iter().position(|l| l.ext.split(' ').any(|x| x == e)) { return Some(i); }
        // app.log.1
        if e.bytes().all(|c| c.is_ascii_digit()) && stem.to_lowercase().ends_with(".log") { return Some(by_id("log")); }
        if matches!(e.as_str(), "bak" | "old" | "orig" | "tmp" | "new" | "sample" | "example" | "template") { return by_file(stem, first); }
    }
    let f = first.trim_start_matches('\u{feff}');
    if let Some(s) = f.strip_prefix("#!") {
        let w = s.trim().rsplit('/').next().unwrap_or("").trim_start_matches("env ").trim_start_matches("-S ").split(' ').next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        return Some(by_id(match w { "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish" => "bash", "node" | "deno" | "bun" => "js", "python" => "python", "pwsh" => "powershell", "Rscript" => "r", "perl" | "ruby" | "lua" | "tclsh" | "php" => if w == "tclsh" { "tcl" } else if w == "php" { "phtml" } else { w }, _ => return None }));
    }
    if f.starts_with("<?xml") { return Some(by_id("xml")); }
    if f.starts_with("<?php") { return Some(by_id("phtml")); }
    if f.len() >= 9 && f.is_char_boundary(9) && f[..9].eq_ignore_ascii_case("<!doctype") { return Some(by_id("html")); }
    if f.starts_with("diff --git") || f.starts_with("--- a/") { return Some(by_id("diff")); }
    if f.starts_with("Windows Registry Editor") { return Some(by_id("registry")); }
    None
}

/// What a text is, only if there is clear evidence that it is code.
pub fn detect(t: &str) -> Option<usize> {
    let t = t[..crate::buf::floor(t, 20_000)].trim();
    if t.len() < 12 { return None; }
    if let Some(i) = by_file("", t.lines().next().unwrap_or("")) { return Some(i); }
    if t.starts_with(['{', '[']) && t.ends_with(['}', ']']) && crate::tools::json(t, 0).is_ok() { return Some(by_id("json")); }
    static RULES: OnceLock<Vec<(&str, usize, fancy_regex::Regex)>> = OnceLock::new();
    let rules = RULES.get_or_init(|| [
        ("rust", 1, r"\bfn \w+\s*[(<]|\blet mut\b|^[ \t]*impl\b.*\{|->\s*[\w&<]+.*\{|\b(?:println|vec|format|assert|assert_eq)!\(|^[ \t]*(?:pub )?use [\w:]+(?:::|;)|^#!?\[\w+|\bmatch \w.*\{$"),
        ("js", 1, r"\b(?:const|let|var) [\w{\[][^=\n]* =(?!=)|\) =>|=> \{|\bfunction\b\s*\w*\(|===|!==|\bconsole\.\w+\(|^import .* from ['\x22]|\bdocument\.\w+|\brequire\(['\x22]"),
        ("ts", 2, r"^(?:export )?(?:interface|type) \w+(?:<.*>)? [={]|\b(?:const|let) \w+: \w+|\w\??: (?:string|number|boolean)\b|\bas const\b"),
        ("csharp", 2, r"^using [\w.]+;|^namespace [\w.]+|\bpublic (?:static|class|void|async|override)\b|\bConsole\.\w+\(|\bstring\[\] args"),
        ("java", 2, r"^import java[\w.]*;|^package [\w.]+;|\bpublic static void main|\bSystem\.out\.\w+\(|@Override"),
        ("cpp", 2, r"^#include\s*<\w+>|\bstd::\w+|\bcout\s*<<|^template\s*<|^using namespace "),
        ("c", 2, r"^#include\s*[<\x22]\w[\w/]*\.h[>\x22]|^#define \w+|\bint main\(|\bprintf\(\x22"),
        ("python", 1, r"^[ \t]*(?:async )?def \w+\(.*\).*:\s*$|^[ \t]*(?:if|for|while|with|elif|class|try|except)\b.*:\s*$|^(?:import [\w., ]+|from [\w.]+ import .+)$|\bprint\(|\bself\.\w+|^if __name__"),
        ("html", 1, r"</\w+>|<\w+(?: [\w-]+=\x22[^\x22]*\x22)+|<(?:br|hr|meta|link|img)\b[^>]*>"),
        ("css", 1, r"^[ \t]*[.#:@*]?[\w-]+[^{}\n;()]*\{\s*$|^[ \t]*[\w-]+:\s[^;\n{]+;\s*$"),
        ("sql", 3, r"^[ \t]*\(?(?:SELECT\b[^;]{1,400}?\bFROM\b\s+\w|INSERT INTO \w|CREATE (?:OR REPLACE )?(?:TABLE|VIEW|INDEX|PROCEDURE|FUNCTION) \w|ALTER TABLE \w|UPDATE \w+ SET |DELETE FROM \w|DROP TABLE \w)|^[ \t]*\(?(?i:select\b[^;]{1,400}?\bfrom\b\s+\w|insert into \w|create (?:or replace )?(?:table|view|index|procedure|function) \w|alter table \w|update \w+ set |delete from \w|drop table \w)[^;]{0,400};"),
        ("go", 2, r"^package \w+$|^func (?:\(.*\) )?\w+\(|\w+ := |\bfmt\.\w+\(|^import \("),
        ("bash", 2, r"^[ \t]*(?:sudo |apt |apt-get |export \w+=|source )|\$\{?\w+\}?.*\bthen$|^[ \t]*(?:fi|done|esac)$|^[ \t]*if \[\[? "),
        ("powershell", 2, r"^[ \t]*\$\w+ = |\b(?:Get|Set|New|Remove|Write|Start|Stop|Invoke|Import)-[A-Z]\w+|\bparam\s*\("),
        ("batch", 2, r"(?i)^@?echo off|^set \w+=|%~?\w+%|^[ \t]*goto :?\w+"),
        ("lua", 2, r"^[ \t]*local \w+(?:, \w+)* =|^[ \t]*(?:local )?function [\w.:]*\(.*\)\s*$|\bthen$"),
        ("ini", 1, r"^\[[\w. -]+\]\s*$|^[\w.-]+\s*=\s*\S.*$"),
        ("yaml", 1, r"^[ \t]*(?:- )?[\w-]+:(?: [\w\x22'./\[{-].*)?$"),
        ("diff", 2, r"^@@ -\d+|^diff --git|^\+\+\+ |^--- "),
        ("ruby", 2, r"^[ \t]*def \w+[?!]?(?:\(.*\))?$|\bdo \|\w+|^require ['\x22]|\bputs "),
    ].into_iter().map(|(id, w, r)| (id, w, fancy_regex::Regex::new(&format!("(?m){r}")).expect(id))).collect());
    let lines = t.lines().filter(|l| !l.trim().is_empty()).count();
    let mut best = ("", 0, 0);
    for (id, w, r) in rules {
        let n = r.find_iter(t).map_while(|m| m.ok()).take(400).count();
        if n * w > best.1 { best = (id, n * w, n); }
    }
    // Lists such as "Milk: 2" and "a = b" are ordinary in notes, so those two need more.
    let loose = matches!(best.0, "yaml" | "ini");
    let ok = if loose { best.2 >= 4 && best.2 * 10 >= lines * 9 && !t.contains("- [") && t.lines().all(|l| l.len() < 120) && !t.lines().any(|l| l.ends_with('.')) } else { best.1 >= 3 && best.2 * 12 >= lines };
    ok.then(|| by_id(best.0))
}

/// How the text in a .txt file wants to be shown.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Txt { Words, /** Words that are lined up with spaces, so every letter must be as wide. */ Even, /** Meant for a program, though it is no language. */ Rough, Code(usize) }
/// Whether a name is that of a text file that people write in.
pub fn txt_name(name: &str) -> bool { name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("text")) }
/// Code is only code here if most of its lines look like it. A few commands among words are still notes.
pub fn txt(name: &str, t: &str) -> Txt {
    let n = name.to_lowercase();
    if n.starts_with("requirements") || n.starts_with("constraints") || matches!(n.as_str(), "robots.txt" | "ads.txt" | "humans.txt" | "llms.txt") { return Txt::Rough; }
    let t = t[..crate::buf::floor(t, 20_000)].trim_start_matches('\u{feff}');
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    let most = |f: &dyn Fn(&str) -> bool, of: usize, all: usize| lines.iter().filter(|l| f(l)).count() * all >= lines.len() * of;
    // 2026-12-07 10:31:05 or [10:31:05.120] at the start of nearly every line.
    let timed = |l: &str| { let h: Vec<u8> = l.bytes().take(40).collect(); let at = h.windows(8).position(|w| w[2] == b':' && w[5] == b':' && [0, 1, 3, 4, 6, 7].iter().all(|i| w[*i].is_ascii_digit())); at.is_some_and(|i| h[..i].iter().all(|c| !c.is_ascii_alphabetic() || *c == b'T')) };
    if lines.len() >= 4 && most(&timed, 7, 10) { return Txt::Code(by_id("log")); }
    if let Some(l) = detect(t) {
        let id = LANGS[l].id;
        // A first line such as <?xml, and JSON that reads well, leave no doubt.
        let sure = id == "json" || by_file("", lines.first().unwrap_or(&"")).is_some();
        let codey = |l: &str| {
            let s = l.trim();
            let item = s.starts_with("- ") || s.starts_with("* ") || s.starts_with("• ") || s.starts_with(|c: char| c.is_ascii_digit());
            !item && (s.ends_with([';', '{', '}', ')', ',', '>', '\\', '(', '[', ']']) || s.len() != l.trim_end().len() || [" = ", " := ", "()", "==", "=>", "->", "+=", "::", "</"].iter().any(|w| s.contains(w)) || s.starts_with(['#', '$', '@', '<', '%']) || s.starts_with("//") || s.starts_with("--") || ["import ", "from ", "def ", "class ", "return ", "export ", "local ", "sudo ", "echo ", "set ", "if [", "fi", "done", "end", "else", "esac"].iter().any(|w| s.starts_with(w)) && !s.ends_with('.'))
        };
        let plain = match id { "yaml" => false, "ini" => lines.iter().any(|l| l.starts_with('[') && l.trim_end().ends_with(']')), "diff" => true, _ => most(&codey, 6, 10) };
        if sure || plain { return Txt::Code(l); }
    }
    // Columns, boxes and pictures made of letters.
    let drawn = |l: &str| { let s = l.trim(); s.contains("   ") || s.contains('\t') || s.contains(|c| matches!(c, '\u{2500}'..='\u{259f}')) || s.starts_with("+--") || s.starts_with("|") && s.ends_with("|") && s.len() > 2 };
    if lines.iter().filter(|l| drawn(l)).count() >= 3 && most(&drawn, 15, 100) { Txt::Even } else { Txt::Words }
}

// ---- colouring ----

fn words(i: usize) -> &'static HashMap<&'static str, u8> {
    static W: [OnceLock<HashMap<&'static str, u8>>; 128] = [const { OnceLock::new() }; 128];
    if let Some(w) = LANGS[i].own { return w; }
    W[i].get_or_init(|| { let l = &LANGS[i]; [(l.kw, KEY), (l.ty, TYPE), (l.lit, NUM)].into_iter().flat_map(|(s, c)| s.split(' ').filter(|w| !w.is_empty()).map(move |w| (w, c))).collect() })
}
pub type Runs = Vec<(u32, u8)>;
/// The last run ends at `end`.
fn push(out: &mut Runs, end: usize, c: u8) { match out.last_mut() { Some(l) if l.0 as usize >= end => {} Some(l) if l.1 == c => l.0 = end as u32, _ => if end > 0 { out.push((end as u32, c)) } } }
fn starts(b: &[u8], i: usize, w: &str, nocase: bool) -> bool { let w = w.as_bytes(); b.len() >= i + w.len() && if nocase { b[i..i + w.len()].eq_ignore_ascii_case(w) } else { &b[i..i + w.len()] == w } }
fn find(b: &[u8], from: usize, w: &str) -> Option<usize> { memchr::memmem::find(&b[from.min(b.len())..], w.as_bytes()).map(|i| i + from) }
fn ident(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' || c >= 128 }

/// Colours one line. `st` is what the line before left open; the answer is what this one does.
pub fn paint(lang: usize, s: &str, st: u32, out: &mut Runs) -> u32 {
    let l = &LANGS[lang];
    // Nobody reads the colours of a line this long.
    let b = &s.as_bytes()[..crate::buf::floor(s, 20_000)];
    let end = match l.kind {
        Kind::Text | Kind::Note => 0,
        Kind::Code => code(lang, b, 0, st, out),
        Kind::Markup => markup(l, b, st, out),
        Kind::Css => css(l, b, 0, st, out),
        Kind::Diff => { push(out, b.len(), match b { [b'+', ..] => STR, [b'-', ..] => KEY, [b'@', ..] => PROP, [b'd', b'i', b'f', b'f', ..] | [b'i', b'n', b'd', b'e', b'x', ..] => PRE, _ => PLAIN }); 0 }
        Kind::Tex => { tex(b, out); 0 }
        Kind::Log => {
            use crate::code::{goes_on, level, stamp, Level::*};
            // What is under an error belongs to it.
            let on = goes_on(s);
            let c = match level(s) { Some(Error) => BAD, Some(Warn) => WARN, Some(Quiet) => DIM, Some(Info) => PLAIN, None if on => st as u8, None => PLAIN };
            let n = if on { 0 } else { stamp(&s[..b.len()]) };
            push(out, n, DIM);
            push(out, b.len(), c);
            c as u32
        }
        Kind::Csv => {
            let (v, next) = crate::code::cells(&s[..crate::buf::floor(s, b.len())], sep(lang), st);
            let k = crate::code::first(st);
            for (i, c) in v.iter().enumerate() { push(out, c.start, DIM); push(out, c.end, [PLAIN, STR, TYPE, FUN, NUM][(i + k) % 5]); }
            next
        }
    };
    push(out, s.len(), PLAIN);
    end
}

// State of `code`: 0 nothing, 1.. inside block comment n-1 (depth above bit 8), 32.. inside string n-32, 64 inside a raw string (its # above bit 8).
fn code(lang: usize, b: &[u8], mut i: usize, mut st: u32, out: &mut Runs) -> u32 {
    let (l, map) = (&LANGS[lang], words(lang));
    let has = |f: u32| l.flags & f != 0;
    let nocase = has(NOCASE);
    let n = b.len();
    let first = i + b[i..].iter().take_while(|c| c.is_ascii_whitespace()).count();
    let mut def = false; // the word before starts a function, so this one is its name
    let mut value = true; // a value may start here, so a slash is a pattern and not a division
    if st == 0 && first < n {
        // Names, sections and labels that start a line.
        let comment = l.line.iter().any(|m| starts(b, first, m, nocase)) || l.block.iter().any(|m| starts(b, first, m.0, nocase));
        if has(SECTION) && b[first] == b'[' && !comment { let e = find(b, first, "]").map_or(n, |e| e + 1 + (b.get(e + 1) == Some(&b']')) as usize); push(out, first, PLAIN); push(out, e, TYPE); i = e; }
        else if has(SYM) && has(PCT) && b[first] == b':' && !comment { push(out, first, PLAIN); push(out, n, TYPE); return 0; } // a batch label
        else if has(COLON | EQ) && !comment {
            let mut at = first;
            while has(COLON) && starts(b, at, "- ", false) { at += 2; while at < n && b[at] == b' ' { at += 1; } }
            let e = at + b[at..].iter().take_while(|c| ident(**c) || matches!(c, b'-' | b'.' | b'/' | b'$' | b'(' | b')' | b'%' | b'*' | b'@')).count();
            let m = e + b[e..].iter().take_while(|c| **c == b' ' || **c == b'\t').count();
            let hit = e > at && match b.get(m) { Some(b':') => has(COLON) && (m + 1 == n || b[m + 1].is_ascii_whitespace() || has(EQ)), Some(b'=') => has(EQ) && b.get(m + 1) != Some(&b'='), Some(b'?' | b'+') => has(EQ) && b.get(m + 1) == Some(&b'='), _ => false };
            if hit { push(out, at, PLAIN); push(out, e, PROP); i = e; }
        }
        if has(HASH) && b[first] == b'#' && !comment {
            let e = first + 1 + b[first + 1..].iter().take_while(|c| **c == b' ').count();
            let e = e + b[e..].iter().take_while(|c| ident(**c)).count();
            push(out, first, PLAIN); push(out, e, PRE);
            i = e;
            if starts(b, first, "#include", false) { let e = find(b, i, ">").map_or(i, |e| e + 1); if b[i..e].contains(&b'<') { push(out, e, STR); i = e; } }
        }
    }
    while i < n {
        // Inside something that began earlier.
        if st != 0 {
            let depth = st >> 8;
            match st & 255 {
                k @ 1..=31 => {
                    let (open, close) = l.block[k as usize - 1];
                    let mut d = depth;
                    let mut at = i;
                    st = loop {
                        let Some(e) = find(b, at, close) else { let mut a = at; if has(NEST) { while let Some(o) = find(b, a, open) { d += 1; a = o + open.len(); } } at = n; break k | d << 8 };
                        if has(NEST) { if let Some(o) = find(&b[..e], at, open) { d += 1; at = o + open.len(); continue; } }
                        at = e + close.len();
                        if d == 0 { break 0; }
                        d -= 1;
                    };
                    push(out, at, COM); i = at;
                }
                k @ 32..=63 => {
                    let close = l.m[k as usize - 32].1;
                    // \1: a backslash means nothing here. \2: the quote is doubled instead.
                    let (raw, close) = (close.as_bytes()[0] < 3, close.trim_start_matches(['\x01', '\x02']));
                    let mut at = i;
                    st = loop {
                        if at >= n { break k; }
                        if !raw && b[at] == b'\\' { at += 2; continue; }
                        if starts(b, at, close, false) { at += close.len(); break 0; }
                        at += 1;
                    };
                    at = at.min(n);
                    push(out, at, STR); i = at;
                }
                _ => {
                    let close = format!("\"{}", "#".repeat(depth as usize));
                    let e = find(b, i, &close).map(|e| e + close.len());
                    push(out, e.unwrap_or(n), STR);
                    st = if e.is_some() { 0 } else { st };
                    i = e.unwrap_or(n);
                }
            }
            value = false;
            continue;
        }
        let c = b[i];
        if c.is_ascii_whitespace() { i += 1; push(out, i, PLAIN); continue; }
        if let Some(k) = l.block.iter().enumerate().filter(|(_, m)| starts(b, i, m.0, nocase) && (m.0.as_bytes()[0] != b'=' || i == 0)).max_by_key(|(_, m)| m.0.len()).map(|(k, _)| k) {
            if !(lang == by_id("pascal") && b.get(i + 1) == Some(&b'$')) {
                i += l.block[k].0.len();
                push(out, i, COM);
                st = k as u32 + 1;
                continue;
            }
        }
        if l.line.iter().any(|m| starts(b, i, m, nocase) && (!has(FIRST) || i == first) && (*m != "#" || i == 0 || !has(VAR | DASH) || b[i - 1].is_ascii_whitespace() || b[i - 1] == b';')) { push(out, n, COM); return 0; }
        if has(RUST) {
            if c == b'r' || c == b'b' && b.get(i + 1) == Some(&b'r') {
                let a = i + 1 + (c == b'b') as usize;
                let h = b[a.min(n)..].iter().take_while(|c| **c == b'#').count();
                if b.get(a + h) == Some(&b'"') && (i == 0 || !ident(b[i - 1])) { i = a + h + 1; push(out, i, STR); st = 64 | (h as u32) << 8; continue; }
            }
            if c == b'\'' {
                let e = i + 1 + b[i + 1..].iter().take_while(|c| ident(**c)).count();
                if e > i + 1 && b.get(e) != Some(&b'\'') { push(out, e, PRE); i = e; continue; }
                let e = if b.get(i + 1) == Some(&b'\\') { find(b, i + 3, "'") } else { find(b, i + 1, "'") }.map_or(n, |e| e + 1);
                push(out, e, STR); i = e; value = false; continue;
            }
            if c == b'#' && matches!(b.get(i + 1), Some(b'[' | b'!')) { let e = b.iter().rposition(|c| *c == b']').filter(|e| *e > i).map_or(n, |e| e + 1); push(out, e, PRE); i = e; continue; }
        }
        if let Some(k) = l.m.iter().enumerate().filter(|(_, m)| starts(b, i, m.0, false)).max_by_key(|(_, m)| m.0.len()).map(|(k, _)| k) { i += l.m[k].0.len(); push(out, i, STR); st = k as u32 + 32; continue; }
        if l.q.as_bytes().contains(&c) && !(has(PRIME) && i > 0 && c == b'\'' && (ident(b[i - 1]) || b[i - 1] == b')' || b[i - 1] == b']')) {
            let mut e = i + 1;
            while e < n && b[e] != c { e += if b[e] == b'\\' && !has(DOUBLED) { 2 } else { 1 }; }
            e = (e + 1).min(n);
            let after = b[e..].iter().find(|c| !c.is_ascii_whitespace());
            let name = has(KEYS) && matches!(after, Some(b':' | b'='));
            push(out, e, if name { PROP } else { STR }); i = e; value = false; continue;
        }
        if has(REGEX) && c == b'/' && value {
            let (mut e, mut set) = (i + 1, false);
            while e < n && (b[e] != b'/' || set) { match b[e] { b'\\' => e += 1, b'[' => set = true, b']' => set = false, _ => {} } e += 1; }
            if e < n { e += 1; e += b[e..].iter().take_while(|c| c.is_ascii_alphabetic()).count(); push(out, e, STR); i = e; value = false; continue; }
        }
        if c.is_ascii_digit() || c == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) && (i == 0 || !ident(b[i - 1])) {
            let mut e = i + 1;
            while e < n && (b[e].is_ascii_alphanumeric() || b[e] == b'_' || b[e] == b'.' && b.get(e + 1).is_some_and(|c| c.is_ascii_digit()) || matches!(b[e], b'+' | b'-') && matches!(b[e - 1], b'e' | b'E') && !starts(b, i, "0x", true)) { e += 1; }
            push(out, e, NUM); i = e; value = false; continue;
        }
        // Names with a mark in front.
        let mark = match c { b'$' if has(VAR) => PROP, b'@' if has(AT) => PRE, b'%' if has(PCT) => PROP, b':' if has(SYM) && i > 0 && b[i - 1] != b':' && !ident(b[i - 1]) => NUM, _ => PLAIN };
        if mark != PLAIN {
            let mut e = i + 1;
            if c == b'%' && has(SYM) { while e < n && (ident(b[e]) || matches!(b[e], b'~' | b'%' | b'*' | b':' | b'(' | b')')) { e += 1; if b[e - 1] == b'%' { break; } } }
            else if matches!(b.get(e), Some(b'{' | b'(')) && c == b'$' { let close = if b[e] == b'{' { "}" } else { ")" }; e = find(b, e, close).map_or(n, |e| e + 1); }
            else { while e < n && (ident(b[e]) || b[e] == b'.' && mark == PRE && c == b'@') { e += 1; } }
            if e > i + 1 { push(out, e, mark); i = e; value = false; continue; }
        }
        if ident(c) || (c == b'.' && l.id == "spice") {
            let mut e = i + 1;
            while e < n && (ident(b[e]) || b[e] == b'-' && has(DASH) && b.get(e + 1).is_some_and(|c| ident(*c)) || matches!(b[e], b'?' | b'!' | b'*') && has(DASH) && has(SYM)) { e += 1; }
            let w = std::str::from_utf8(&b[i..e]).unwrap_or("");
            let low;
            let w2 = if nocase { low = w.to_ascii_lowercase(); low.as_str() } else { w };
            let dot = i > 0 && (b[i - 1] == b'.' && b.get(i.wrapping_sub(2)) != Some(&b'.') || i > 1 && &b[i - 2..i] == b"->");
            let next = b[e..].iter().find(|c| **c != b' ').copied().unwrap_or(0);
            let call = next == b'(' || has(RUST) && b.get(e) == Some(&b'!') && b.get(e + 1) != Some(&b'=') || has(DASH) && has(SYM) && i > 0 && b[i - 1] == b'(';
            let hit = if dot { None } else { map.get(w2).copied() };
            let class = hit.unwrap_or(if call || def { FUN } else if dot { PROP } else if c.is_ascii_uppercase() && !nocase && e - i > 1 { if b[i..e].iter().any(|c| c.is_ascii_lowercase()) { TYPE } else { NUM } } else { PLAIN });
            let e2 = if class == FUN && b.get(e) == Some(&b'!') { e + 1 } else { e };
            push(out, e2, class);
            value = class == KEY;
            def = class == KEY && matches!(w2, "fn" | "def" | "function" | "func" | "fun" | "sub" | "proc" | "procedure" | "defp");
            i = e2;
            continue;
        }
        value = !matches!(c, b')' | b']' | b'}');
        i += 1;
        push(out, i, PLAIN);
    }
    st
}

// State of `css`: 1 inside a comment, 2 inside a block (so `name:` is a property), both added together.
fn css(l: &Lang, b: &[u8], mut i: usize, st: u32, out: &mut Runs) -> u32 {
    let n = b.len();
    let (mut com, mut depth) = (st & 1 != 0, st >> 1 & 63);
    while i < n {
        if com { let e = find(b, i, "*/"); com = e.is_none(); i = e.map_or(n, |e| e + 2); push(out, i, COM); continue; }
        let c = b[i];
        if starts(b, i, "/*", false) { com = true; i += 2; push(out, i, COM); continue; }
        if !l.line.is_empty() && starts(b, i, "//", false) && (i == 0 || b[i - 1] != b':') { push(out, n, COM); break; }
        let name = |i: usize| i + b[i..].iter().take_while(|c| ident(**c) || **c == b'-').count();
        let (e, class) = match c {
            b'"' | b'\'' => { let mut e = i + 1; while e < n && b[e] != c { e += if b[e] == b'\\' { 2 } else { 1 }; } ((e + 1).min(n), STR) }
            b'{' => { depth = (depth + 1).min(63); (i + 1, PLAIN) }
            b'}' => { depth = depth.saturating_sub(1); (i + 1, PLAIN) }
            b'@' | b'$' => (name(i + 1), if c == b'@' { PRE } else { PROP }),
            b'#' | b'.' if i + 1 < n && (ident(b[i + 1]) && !(c == b'.' && b[i + 1].is_ascii_digit()) || b[i + 1] == b'-') => {
                let e = name(i + 1);
                let hex = c == b'#' && depth > 0 && b[..i].contains(&b':') && b[i + 1..e].iter().all(|c| c.is_ascii_hexdigit());
                (e, if hex { NUM } else { TYPE })
            }
            b'0'..=b'9' => (i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'%')).count(), NUM),
            c if ident(c) || c == b'-' => {
                let e = name(i).max(i + 1);
                let after = b[e..].iter().position(|c| *c != b' ').map(|k| b[e + k]);
                // `a:hover {` is a selector, `color: red;` is a property.
                let prop = after == Some(b':') && (depth > 0 || starts(b, i, "--", false)) && !(b[e..].contains(&b'{') && !b[e..].contains(&b';'));
                let tag = depth == 0 || b[e..].contains(&b'{');
                (e, if after == Some(b'(') && e < n && b[e] == b'(' { FUN } else if prop { PROP } else if tag && !b[..i].contains(&b'@') { TYPE } else { PLAIN })
            }
            _ => (i + 1, PLAIN),
        };
        i = e.min(n);
        push(out, i, class);
    }
    com as u32 | depth << 1
}

// State of `markup`, in the top byte: 0 text, 1 inside a tag, 2 comment, 3 script, 4 style, 5 PHP, 6 a tag that opens a script, 7 one that opens a style, 8 CDATA. The rest belongs to the script or style.
fn markup(l: &Lang, b: &[u8], st: u32, out: &mut Runs) -> u32 {
    let n = b.len();
    let (mut mode, mut inner, mut i) = (st >> 24, st & 0xff_ffff, 0);
    let html = l.flags & NOCASE != 0;
    while i < n || (n == 0 && i == 0) {
        match mode {
            2 | 8 => { let close = if mode == 2 { "-->" } else { "]]>" }; let e = find(b, i, close); i = e.map_or(n, |e| e + 3); push(out, i, if mode == 2 { COM } else { STR }); if e.is_some() { mode = 0; } }
            3 | 4 | 5 => {
                let close = match mode { 3 => "</script", 4 => "</style", _ => "?>" };
                let e = (i..n).find(|k| starts(b, *k, close, true));
                let part = &b[..e.unwrap_or(n)];
                inner = if mode == 4 { css(&LANGS[by_id("css")], part, i, inner, out) } else { code(by_id(if mode == 3 { "js" } else { "php" }), part, i, inner, out) };
                push(out, part.len(), PLAIN);
                i = part.len();
                if e.is_some() { if mode == 5 { i += 2; push(out, i, PRE); } mode = 0; inner = 0; }
            }
            1 | 6 | 7 => {
                let c = b.get(i).copied().unwrap_or(b' ');
                if i >= n { break; }
                match c {
                    b'>' => { i += 1; push(out, i, TYPE); mode = match mode { 6 => 3, 7 => 4, _ => 0 }; inner = 0; }
                    b'/' | b'?' => { i += 1; push(out, i, TYPE); if b.get(i) == Some(&b'>') { mode = 1; } }
                    b'"' | b'\'' => { i = find(b, i + 1, if c == b'"' { "\"" } else { "'" }).map_or(n, |e| e + 1); push(out, i, STR); }
                    c if ident(c) || matches!(c, b'@' | b':' | b'#' | b'*' | b'(' | b'[') => { let e = i + 1 + b[i + 1..].iter().take_while(|c| ident(**c) || matches!(c, b'-' | b':' | b'.' | b')' | b']')).count(); push(out, e, if i > 0 && b[i - 1] == b'=' { STR } else { PROP }); i = e; }
                    _ => { i += 1; push(out, i, PLAIN); }
                }
            }
            _ => {
                if i >= n { break; }
                if starts(b, i, "<!--", false) { mode = 2; i += 4; push(out, i, COM); }
                else if starts(b, i, "<![CDATA[", false) { mode = 8; i += 9; push(out, i, PRE); }
                else if starts(b, i, "<?php", true) || starts(b, i, "<?=", false) { i += if b[i + 2] == b'=' { 3 } else { 5 }; push(out, i, PRE); mode = 5; inner = 0; }
                else if b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?' | b'_')) {
                    let a = i + 2;
                    let e = a + b[a.min(n)..].iter().take_while(|c| ident(**c) || matches!(c, b'-' | b':' | b'.')).count();
                    let pre = matches!(b[i + 1], b'!' | b'?');
                    push(out, e, if pre { PRE } else { TYPE });
                    mode = if html && starts(b, i, "<script", true) { 6 } else if html && starts(b, i, "<style", true) { 7 } else { 1 };
                    i = e;
                }
                else if b[i] == b'&' { let e = find(&b[..n.min(i + 12)], i, ";").filter(|e| b[i + 1..*e].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'#')).map_or(i + 1, |e| e + 1); push(out, e, if e > i + 1 { NUM } else { PLAIN }); i = e; }
                else { i = b[i + 1..].iter().position(|c| matches!(c, b'<' | b'&')).map_or(n, |k| i + 1 + k); push(out, i, PLAIN); }
            }
        }
        if n == 0 { break; }
    }
    mode << 24 | inner
}

fn tex(b: &[u8], out: &mut Runs) {
    let (mut i, n) = (0, b.len());
    while i < n {
        let (e, c) = match b[i] {
            b'%' => (n, COM),
            b'\\' => { let e = i + 1 + b[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic() || **c == b'@').count(); (e.max(i + 2).min(n), KEY) }
            b'$' => (find(b, i + 1 + (b.get(i + 1) == Some(&b'$')) as usize, "$").map_or(n, |e| e + 1), STR),
            b'{' | b'}' | b'[' | b']' => (i + 1, TYPE),
            _ => (i + 1, PLAIN),
        };
        push(out, e, c);
        i = e;
    }
}

// ---- outline ----

/// A line that starts something worth jumping to: its name and how deep it is.
pub fn outline(lang: usize, s: &str) -> Option<(usize, String)> {
    let l = &LANGS[lang];
    let pad: usize = s.bytes().take_while(|c| c.is_ascii_whitespace()).map(|c| if c == b'\t' { 4 } else { 1 }).sum();
    let t = s.trim();
    if t.is_empty() || t.len() > 400 { return None; }
    if l.kind == Kind::Note { let n = t.bytes().take_while(|c| *c == b'#').count(); return (pad == 0 && (1..=6).contains(&n) && t.as_bytes().get(n) == Some(&b' ')).then(|| (n - 1, t[n..].trim().trim_end_matches('#').trim().to_string())); }
    if l.kind == Kind::Tex { for (d, w) in ["\\part", "\\chapter", "\\section", "\\subsection", "\\subsubsection"].into_iter().enumerate() { if let Some(r) = t.strip_prefix(w).map(|r| r.trim_start_matches('*')).and_then(|r| r.strip_prefix('{')) { return Some((d.saturating_sub(1), r.split('}').next()?.into())); } } return None; }
    if l.flags & SECTION != 0 && t.starts_with('[') { return Some((0, t.trim_matches(['[', ']']).into())); }
    if l.kind == Kind::Css { return (t.ends_with('{') && t.len() > 1).then(|| (pad / 2, t.trim_end_matches('{').trim().into())); }
    if l.kind != Kind::Code || l.flags & (KEYS | SECTION) != 0 || l.line.iter().any(|m| t.starts_with(m)) || t.starts_with("/*") || t.starts_with('*') { return None; }
    if l.id == "makefile" { return t.split_once(':').filter(|(a, r)| pad == 0 && !r.starts_with('=') && !a.contains([' ', '$', '='])).map(|p| (0, p.0.into())); }
    let name = |s: &str| -> String { s.trim_start().chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-' | '?' | '!' | '~' | '$')).collect::<String>().trim_end_matches([':', '.', '-']).to_string() };
    let mut r = t;
    loop {
        let w: &str = r.split([' ', '\t', '(', '<', '{']).next().unwrap_or("");
        let low = w.to_lowercase();
        let rest = r[w.len()..].trim_start();
        if w.is_empty() { return None; }
        match low.as_str() {
            "pub" => { r = if r[w.len()..].starts_with('(') { rest.split_once(')').map_or("", |p| p.1).trim_start() } else { rest }; continue; }
            "export" | "default" | "async" | "public" | "private" | "protected" | "internal" | "static" | "final" | "abstract" | "sealed" | "partial" | "unsafe" | "extern" | "inline" | "override" | "virtual" | "open" | "data" | "local" | "declare" | "constexpr" | "suspend" | "readonly" | "\"c\"" if !rest.is_empty() => { r = rest; continue; }
            "fn" | "function" | "def" | "class" | "struct" | "enum" | "trait" | "interface" | "namespace" | "module" | "mod" | "func" | "fun" | "sub" | "proc" | "procedure" | "defmodule" | "defp" | "record" | "protocol" | "extension" | "object" | "contract" | "message" | "service" | "package" | "macro" | "subroutine" | "program" | "impl" | "union" | "resource" | "macro_rules!" | "actor" | "type" | "constructor" | "defun" | "defmacro" => {
                if t.ends_with(';') && !matches!(low.as_str(), "procedure" | "function" | "package") { return None; }
                if low == "impl" { let x = rest.strip_prefix('<').map_or(rest, |_| rest.split_once('>').map_or(rest, |p| p.1)).trim().trim_end_matches('{').trim(); return Some((pad / 4, x.into())); }
                // Go's methods name what they belong to first.
                let rest = if low == "func" && rest.starts_with('(') { rest.split_once(')').map_or("", |p| p.1) } else { rest.trim_start_matches('*') };
                let x = name(rest);
                return (!x.is_empty()).then_some((pad / 4, x));
            }
            "create" if l.id == "sql" => return Some((0, rest.trim_end_matches(['(', ';']).trim().into())),
            "(defun" | "(define" | "(defn" | "(defmacro" | "(defclass" => return Some((0, name(rest.trim_start_matches('(')))),
            _ => break,
        }
    }
    // A function in the C family: a name before brackets, then a brace or nothing.
    if !l.block.iter().any(|b| b.0 == "/*") || t.ends_with([';', ',']) || r.contains('=') && !r.contains("==") && r.find('=') < r.find('(') { return None; }
    let p = r.find('(')?;
    let x: String = { let h = r[..p].trim_end(); h[h.rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '~' | '$'))).map_or(0, |i| i + h[i..].chars().next().map_or(1, |c| c.len_utf8()))..].into() };
    let kind = words(lang).get(x.as_str());
    let typed = r[..p].trim_end().len() > x.len();
    let body = t.ends_with('{') || t.ends_with(')') && typed && !matches!(l.id, "js" | "ts");
    (!x.is_empty() && kind != Some(&KEY) && body && !x.starts_with(|c: char| c.is_ascii_digit()) && !r.starts_with('.') && !matches!(r.split(' ').next(), Some("return" | "else" | "if" | "throw" | "new" | "await" | "case" | "for" | "while" | "let" | "const" | "var" | "match" | "switch" | "with" | "use" | "using")) && (typed || pad > 0) && pad <= 12).then_some((pad / 4, x))
}

#[cfg(test)]
mod txt_tests {
    use super::*;
    fn id(t: &str) -> &'static str { match txt("a.txt", t) { Txt::Code(l) => LANGS[l].id, Txt::Words => "words", Txt::Even => "even", Txt::Rough => "rough" } }
    #[test]
    fn notes_stay_notes() {
        for t in ["", "Milk: 2\nEggs: 12\nBread: 1\nTea: 3\nRice: 4", "todo for the trip:\n- call Ana\n- if it rains:\n- buy tickets\nwith the others:\nfor later:\nif there is time:\nread the book",
            "To fix the sound I ran Get-Service and then Restart-Service.\nIt worked after the second try.\nAsk about it next time.\nAlso Start-Sleep was needed once.", "Game ideas\n1. A lantern that talks (maybe)\n2. A map (hand drawn)\n3. Music by Sam (ask)\nselect a hero from the list, then update the score\nreally long line about nothing in particular that goes on and on",
            "- fix the fn main() thing\n- let mut is needed\n- vec![] or not\n- use std::fs; maybe\nThat is all for today.", "a = apples\nb = bananas\nc = cherries\nd = dates\ne = elderberries", "買い物\n牛乳\n卵\n明日は早く起きる。", "09:30 woke up\n10:15 tea\n12:00 lunch\n15:45 walk\n"] { assert_eq!(id(t), "words", "{t}"); }
    }
    #[test]
    fn code_is_code() {
        for (want, t) in [("rust", "use std::fs;\n\nfn main() {\n    let mut n = 0;\n    for i in 0..9 {\n        n += i;\n    }\n    println!(\"{n}\");\n}\n"), ("python", "import os\n\ndef go(a):\n    for f in os.listdir(a):\n        print(f)\n    return 1\n\ngo('.')\n"),
            ("json", "{\"a\": 1, \"b\": [1, 2, 3]}"), ("xml", "<?xml version=\"1.0\"?>\n<a>one</a>"), ("batch", "@echo off\nset A=1\necho %A%\ngoto end\n:end"), ("ini", "[video]\nwidth=1920\nheight=1080\nfull=1\nvsync=0\n"),
            ("log", "2026-12-07 10:31:05 started\n2026-12-07 10:31:06 ready\n2026-12-07 10:31:09 error: no file\n2026-12-07 10:32:00 stopped"), ("log", "[10:31:05.120] a\n[10:31:06.120] b\n[10:31:07.120] c\n[10:31:08.120] d"),
            ("js", "const a = 1;\nconst b = (x) => {\n  return x + a;\n};\nconsole.log(b(2));\n")] { assert_eq!(id(t), want, "{t}"); }
        assert_eq!(id("Name      Price     Left\nTea       3         12\nRice      4         9\nMilk      1         0"), "even");
        assert_eq!(txt("requirements-dev.txt", "flask==2\n"), Txt::Rough);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn show(lang: &str, text: &str) -> Vec<(String, u8)> {
        let (i, mut st, mut v) = (by_id(lang), 0, vec![]);
        for s in text.split('\n') {
            let mut out = vec![];
            st = paint(i, s, st, &mut out);
            let mut a = 0;
            for (e, c) in out { assert!(e as usize > a && s.is_char_boundary(e as usize), "{lang} {s} {e}"); v.push((s[a..e as usize].to_string(), c)); a = e as usize; }
            assert_eq!(a, s.len(), "{lang}: {s}");
        }
        v
    }
    fn class(v: &[(String, u8)], w: &str) -> u8 { v.iter().find(|p| p.0.trim() == w).unwrap_or_else(|| panic!("{w} in {v:?}")).1 }

    #[test]
    fn languages_people_made() {
        add_own(crate::npp::languages(&crate::npp::TEMPLATE.replace("NAME2", "zz").replace("NAME", "Zed")));
        let l = by_file("a.ZZ", "").unwrap();
        assert_eq!((LANGS[l].name, by_id("own:zed"), by_id("rust")), ("Zed", l, BUILT.iter().position(|l| l.id == "rust").unwrap()));
        let mut v = vec![];
        assert_eq!(paint(l, "if text 'a\\'b' # note", 0, &mut v), 0);
        assert_eq!(v, [(2, KEY), (3, PLAIN), (7, TYPE), (8, PLAIN), (14, STR), (15, PLAIN), (21, COM)]);
        // Saved again, it keeps its place in the list.
        add_own(vec![Own { name: "Zed".into(), words: vec![("then".into(), 1)], ..Default::default() }]);
        let mut v = vec![];
        paint(l, "then", 0, &mut v);
        assert_eq!((by_id("own:zed"), v), (l, vec![(4, KEY)]));
    }
    #[test]
    fn colours_common_languages() {
        let v = show("rust", "fn main<'a>() { let s = r#\"a \" b\"#; println!(\"{}\", 'x'); /* a /* b */ c\n still */ x.len() }");
        for (w, c) in [("fn", KEY), ("main", FUN), ("'a", PRE), ("r#\"a \" b\"#", STR), ("println!", FUN), ("'x'", STR), ("still */", COM), ("len", FUN)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("python", "@wraps\ndef f(self): return \"\"\"a\nb\"\"\" # c");
        for (w, c) in [("@wraps", PRE), ("def", KEY), ("f", FUN), ("b\"\"\"", STR), ("# c", COM)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("html", "<p class=\"a\">x &amp; y</p><script>const a = 1 // <b>\n</script><!-- a\nb --><i>");
        for (w, c) in [("<p", TYPE), ("class", PROP), ("\"a\"", STR), ("&amp;", NUM), ("const", KEY), ("// <b>", COM), ("b -->", COM)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("json", "{ \"a\": [1, \"b\", true] }");
        for (w, c) in [("\"a\"", PROP), ("1", NUM), ("\"b\"", STR), ("true", NUM)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("css", ".a:hover { color: #fff; width: calc(1px + 2%) }");
        for (w, c) in [(".a", TYPE), ("color", PROP), ("#fff", NUM), ("calc", FUN)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("js", "const r = /[/]a/g, q = a / b / c; `x\n${y}`");
        assert_eq!((class(&v, "/[/]a/g"), class(&v, "${y}`")), (STR, STR));
        assert!(!v.iter().any(|p| p.0.contains("/ b /") && p.1 == STR));
        let v = show("batch", "@echo off\nrem hello\n:start\nset A=%PATH%");
        for (w, c) in [("rem hello", COM), (":start", TYPE), ("%PATH%", PROP)] { assert_eq!(class(&v, w), c, "{w}"); }
        let v = show("yaml", "- name: \"x\" # c\n  url: http://a#b");
        assert_eq!((class(&v, "name"), class(&v, "# c"), class(&v, "url")), (PROP, COM, PROP));
        assert!(!v.iter().any(|p| p.0.contains("#b") && p.1 == COM));
        assert_eq!(class(&show("sql", "SELECT 'it''s\nok' FROM t"), "FROM"), KEY);
    }
    /// Every language over odd text, cut anywhere: no crash, and every byte has a colour.
    #[test]
    fn no_text_breaks_a_language() {
        let odd = "a'b\"c`d/*e//f#g$h@i%j{k(l[m<!--n<?php o<script>p</script>\\q\u{0}日本👍 'é' r#\"x \"\"\" ''' -- ; : = 0x1f 1.5e-3 .5 ]]> */ --> :x =begin ";
        let cut: Vec<usize> = (0..=odd.len()).filter(|i| odd.is_char_boundary(*i)).collect();
        for l in LANGS.iter() { for i in &cut { show(l.id, &format!("{}\n{}\n\n{}", &odd[*i..], &odd[..*i], odd)); outline(by_id(l.id), &odd[*i..]); } }
        assert!(BUILT.len() < 110);
    }
    #[test]
    fn knows_files_by_name_and_first_line() {
        let n = |f, s| by_file(f, s).map(|i| LANGS[i].id);
        for (f, id) in [("main.rs", "rust"), ("A.CPP", "cpp"), ("Makefile", "makefile"), ("x.tar.yml", "yaml"), ("notes.md", "note"), ("a.txt", "text"), ("b.php", "phtml"), ("app.config", "xml"), ("x.json.bak", "json"), (".gitignore", "properties")] { assert_eq!(n(f, ""), Some(id), "{f}"); }
        assert_eq!((n("run", "#!/usr/bin/env python3"), n("x", "<?xml version"), n("readme", "hi"), n("a.m", "#import <x>")), (Some("python"), Some("xml"), None, Some("objc")));
    }
    #[test]
    fn needs_evidence_to_call_it_code() {
        let d = |s| detect(s).map(|i| LANGS[i].id);
        for s in ["Buy milk, eggs and bread\nCall Aya (about the lamp)", "# Weekend\n\n- [ ] a\n- [x] b: later\n", "Dear all,\n\nLet me know if 5 = 5; thanks.\n\nBest,\nSam", "Milk: 2\nEggs: 12\nBread: 1", "From: a\nTo: b\nSubject: select a date from the list.\n\nHello there.", "The class is full.\nImport duty is high.\nReturn the form."] { assert_eq!(d(s), None, "{s}"); }
        for (s, id) in [("{\"a\": 1, \"b\": [2, 3]}", "json"), ("use std::fs;\n\nfn main() {\n    let mut x = 1;\n    println!(\"{x}\");\n}", "rust"), ("import os\n\ndef f(a):\n    if a:\n        print(a)\n", "python"), ("const a = 1;\nconst f = (x) => x + a;\nconsole.log(f(2));", "js"),
            ("SELECT name, age FROM users WHERE age > 3;", "sql"), ("#include <stdio.h>\nint main(void) {\n    printf(\"hi\");\n}", "c"), (".a {\n  color: red;\n  margin: 0;\n}", "css"), ("using System;\nnamespace A {\n public class B {}\n}", "csharp"), ("<div class=\"a\">\n  <p>hi</p>\n</div>", "html")] { assert_eq!(d(s), Some(id), "{s}"); }
    }
    #[test]
    fn outlines() {
        let o = |l, s| outline(by_id(l), s).map(|p| p.1);
        assert_eq!(o("rust", "    pub(crate) fn run(&self) {").as_deref(), Some("run"));
        assert_eq!(o("rust", "impl<T> Show for List<T> {").as_deref(), Some("Show for List<T>"));
        assert_eq!(o("c", "static int add(int a, int b) {").as_deref(), Some("add"));
        assert_eq!(o("csharp", "    public async Task<int> Get(int a)").as_deref(), Some("Get"));
        assert_eq!(o("go", "func (s *Server) Run() error {").as_deref(), Some("Run"));
        for (l, s) in [("c", "    if (a) {"), ("c", "    run(a);"), ("js", "  return f(a)"), ("rust", "    for x in y() {"), ("js", "});")] { assert_eq!(o(l, s), None, "{s}"); }
        assert_eq!(outline(NOTE, "## Ideas"), Some((1, "Ideas".into())));
    }
}
