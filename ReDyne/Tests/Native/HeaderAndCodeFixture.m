#import <Foundation/Foundation.h>

@protocol FixtureProtocol
@property (nonatomic, readonly) int value;
@optional
- (void)resetValue;
@end

@interface FixtureOwner : NSObject <FixtureProtocol> {
    int _value;
}
@property (class, nonatomic, readonly) int capacity;
@end

@implementation FixtureOwner
- (int)value { return _value; }
+ (int)capacity { return 12; }
@end

@interface NSString (FixtureExtras)
- (int)fixtureLength;
@end
@implementation NSString (FixtureExtras)
- (int)fixtureLength { return (int)self.length; }
@end

@interface NSArray (FixtureExtras)
- (int)fixtureCount;
@end
@implementation NSArray (FixtureExtras)
- (int)fixtureCount { return (int)self.count; }
@end

// A quoted name in the string pool is not a defined Objective-C class.
const char *fixture_literal = "_OBJC_CLASS_$_FabricatedFromLiteral";

__attribute__((noinline)) int fixture_first(void) { return 17; }
__attribute__((noinline)) int fixture_second(void) { return 37; }

// Two returns in one function exercise the linker's boundaries independently of prologues.
__asm__(".text\n"
        ".globl _fixture_multi_exit\n"
        "_fixture_multi_exit:\n"
        "cbz w0, 1f\n"
        "mov w0, #7\n"
        "ret\n"
        "1: mov w0, #9\n"
        "ret\n");
